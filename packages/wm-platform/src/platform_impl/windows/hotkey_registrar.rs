use std::collections::HashMap;
use std::path::PathBuf;

use tokio::sync::mpsc::UnboundedSender;

use winapi::um::winuser::{RegisterHotKey, UnregisterHotKey, WM_HOTKEY};

use crate::{Dispatcher, Key, KeyCode, Keybinding, platform_event::KeybindingEvent, DispatcherExtWindows};

/// Registers OS-level hotkeys for keybindings that include the Win key.
#[derive(Debug)]
pub(crate) struct HotkeyRegistrar {
  ids: Vec<i32>,
  callback_id: Option<usize>,
  pub(crate) failed: Vec<Keybinding>,
}

impl HotkeyRegistrar {
  pub fn new(
    dispatcher: &Dispatcher,
    keybindings: &[Keybinding],
    event_tx: UnboundedSender<KeybindingEvent>,
  ) -> crate::Result<Option<Self>> {
    // Collect keybindings that contain Win modifier.
    let win_kbs: Vec<Keybinding> = keybindings
      .iter()
      .filter(|kb| kb.keys().iter().any(|k| matches!(k, Key::Win | Key::LWin | Key::RWin | Key::Cmd)))
      .cloned()
      .collect();

    if win_kbs.is_empty() {
      return Ok(None);
    }

    // Register hotkeys on the event loop thread and collect successful
    // registrations to a map we can query from the wndproc callback.
    let (registrations, failed_kbs): (HashMap<i32, Keybinding>, Vec<Keybinding>) =
      dispatcher.dispatch_sync(|| {
        let mut regs: HashMap<i32, Keybinding> = HashMap::new();
        let mut local_failed: Vec<Keybinding> = Vec::new();
        let mut next_id: i32 = 1;

      for kb in &win_kbs {
        let trigger = kb.trigger_key();

        // Compute modifier mask using literal values:
        // MOD_ALT = 0x0001, MOD_CONTROL = 0x0002, MOD_SHIFT = 0x0004, MOD_WIN = 0x0008
        let mut mods: u32 = 0;
        if kb.keys().iter().any(|k| matches!(k, Key::Alt | Key::LAlt | Key::RAlt)) {
          mods |= 0x0001u32;
        }
        if kb.keys().iter().any(|k| matches!(k, Key::Ctrl | Key::LCtrl | Key::RCtrl)) {
          mods |= 0x0002u32;
        }
        if kb.keys().iter().any(|k| matches!(k, Key::Shift | Key::LShift | Key::RShift)) {
          mods |= 0x0004u32;
        }
        mods |= 0x0008u32; // MOD_WIN

        let vk = match KeyCode::try_from(*trigger) {
          Ok(code) => code.0 as u32,
          Err(_) => continue,
        };

        let id = next_id;
        next_id += 1;

        unsafe {
          // RegisterHotKey expects HWND (use NULL for thread), id: i32, fsModifiers: u32, vk: u32
          let mut ok = RegisterHotKey(std::ptr::null_mut(), id, mods as u32, vk as u32) != 0;
          let mut used_mods = mods;

          // If initial registration failed and WIN is involved, try a few
          // fallbacks (Win+Ctrl, Win+Alt, Win+Ctrl+Alt) because some
          // pure Win+key combos are reserved by the OS.
          if !ok && (mods & 0x0008u32) != 0 {
            let fallback_candidates = [0x0008u32 | 0x0002u32, 0x0008u32 | 0x0001u32, 0x0008u32 | 0x0002u32 | 0x0001u32];
            for &fm in &fallback_candidates {
              if RegisterHotKey(std::ptr::null_mut(), id, fm as u32, vk as u32) != 0 {
                ok = true;
                used_mods = fm;
                break;
              }
            }
          }

          // Write to a debug file as a fallback for environments where
          // tracing may not be visible.
          let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(hotkey_debug_log_path())
            .and_then(|mut f| {
              use std::io::Write;
              let _ = if ok {
                writeln!(f, "OK id={} mods=0x{:x} vk=0x{:x} -> {:?}", id, used_mods, vk, kb)
              } else {
                writeln!(f, "FAIL mods=0x{:x} vk=0x{:x} -> {:?}", mods, vk, kb)
              };
              Ok(())
            });

          if ok {
            tracing::info!("Registered hotkey id={} mods=0x{:x} vk=0x{:x} for {:?}", id, used_mods, vk, kb);
            regs.insert(id, kb.clone());
          } else {
            tracing::warn!("Failed to register hotkey mods=0x{:x} vk=0x{:x} for {:?}", mods, vk, kb);
            local_failed.push(kb.clone());
          }
        }
      }

        (regs, local_failed)
      })?;

    let regs_clone = registrations.clone();
    let cb = Box::new(move |_, msg, wparam, lparam| {
      if msg == WM_HOTKEY as u32 {
        let id = wparam as i32;
        let _ = std::fs::OpenOptions::new()
          .create(true)
          .append(true)
          .open(hotkey_debug_log_path())
          .and_then(|mut f| {
            use std::io::Write;
            let _ = writeln!(f, "WM_HOTKEY id={} lparam=0x{:x}", id, lparam);
            Ok(())
          });

        tracing::debug!("WM_HOTKEY received id={} lparam=0x{:x}", id, lparam);
        if let Some(kb) = regs_clone.get(&id) {
          tracing::info!("Hotkey triggered id={} -> {:?}", id, kb);
          let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(hotkey_debug_log_path())
            .and_then(|mut f| {
              use std::io::Write;
              let _ = writeln!(f, "TRIGGER id={} -> {:?}", id, kb);
              Ok(())
            });

          // Send event asynchronously; best-effort.
          let _ = event_tx.send(KeybindingEvent(kb.clone()));
          return Some(1);
        } else {
          tracing::warn!("WM_HOTKEY for unknown id={}", id);
        }
      }

      None
    });

    let callback_id = dispatcher.register_wndproc_callback(cb)?;

    Ok(Some(Self {
      ids: registrations.keys().copied().collect(),
      callback_id: Some(callback_id),
      failed: failed_kbs,
    }))
  }
}

fn hotkey_debug_log_path() -> PathBuf {
  if let Ok(userprofile) = std::env::var("USERPROFILE") {
    return PathBuf::from(userprofile)
      .join(".glzr")
      .join("glazewm")
      .join("hotkey_debug.log");
  }

  if let Ok(home) = std::env::var("HOME") {
    return PathBuf::from(home)
      .join(".glzr")
      .join("glazewm")
      .join("hotkey_debug.log");
  }

  PathBuf::from("hotkey_debug.log")
}
impl Drop for HotkeyRegistrar {
  fn drop(&mut self) {
    // Best-effort unregister hotkeys on the event loop thread.
    // We cannot return errors from Drop, so swallow failures.
    // Use a cloned list since we cannot capture dispatcher here; hotkeys
    // were registered on the event loop thread and will be cleaned by OS
    // when thread exits if we fail.
    for id in &self.ids {
      tracing::info!("Unregistering hotkey id={}", id);
      unsafe {
        let _ = UnregisterHotKey(std::ptr::null_mut(), *id);
      }
    }
  }
}
