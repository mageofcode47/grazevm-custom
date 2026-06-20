Guia de compilação e instalação — GlazeWM (atualizado)

Este documento descreve como compilar o código atualizado do GlazeWM e como instalar o pacote de forma que a ocultação da barra de tarefas do Windows seja ativada nativamente no install (startup).

Pré-requisitos

- Rust (stable) instalado via `rustup`.
- Toolchain Windows (recomendado: `stable-x86_64-pc-windows-msvc`) e Visual C++ Build Tools instalados.
- `winget` (opcional, usado pelo instalador para FlowLauncher e YASB).
- PowerShell para executar os scripts de instalação.

Compilando (modo release)

Abra um PowerShell com seu usuário de desenvolvimento e, na raiz do repositório (`glazewm`), execute:

```powershell
# Atualiza toolchain e compila todo o workspace em release
rustup default stable
rustup toolchain install stable-x86_64-pc-windows-msvc
cargo build --release

cd 'c:\Users\CodE\sway-win\glazewm' ; cp target\release\glazewm.exe "C:\Users\CodE\AppData\Local\Programs\GlazeWM\glazewm.exe" -Force; cp target\release\glazewm-cli.exe "C:\Users\CodE\AppData\Local\Programs\GlazeWM\glazewm-cli.exe" -Force; echo copied
```
 cd 'C:\Users\CodE\AppData\Local\Programs\GlazeWM' ; .\glazewm-cli.exe start ; Start-Sleep -Seconds 1 ; Get-Content -Path "$env:USERPROFILE\.glzr\glazewm\errors.log" -Tail 80  
Os binários serão gerados em `glazewm\target\release\` (ex.: `glazewm.exe` e `glazewm-cli.exe`).

Gerando o instalador (zip ou MSI)

Para criar um instalador ZIP que contém binários, scripts e templates, use:

```powershell
# Empacota um ZIP instalador em %TEMP% (ou use o parâmetro -OutZip para escolher caminho)
powershell -ExecutionPolicy Bypass -File tools\build_installer.ps1
```

Se você possui o WiX Toolset (`candle.exe` e `light.exe`) e arquivos `.wxs` válidos em `glazewm\resources\wix`, o `build_installer.ps1` tentará gerar um MSI automaticamente.

Instalação por usuário (instalador por script)

O repositório contém um script de instalação por usuário que copia os binários para `%LOCALAPPDATA%\Programs\GlazeWM`, escreve a configuração inicial e cria atalhos no menu Iniciar.

Para instalar para o usuário atual e registrar o GlazeWM para iniciar automaticamente (modo que ativa a ocultação nativa da barra):

```powershell
# Execute como o próprio usuário alvo (não como SYSTEM). O parâmetro -AutoStart registra o script start_glazewm.ps1 no Run do registro.
powershell -ExecutionPolicy Bypass -File tools\create_installer.ps1 -TargetUser $env:USERNAME -AutoStart
```

O que o instalador faz ao usar `-AutoStart`

- Copia `start_glazewm.ps1` e `hide_taskbar_manual.ps1` para a pasta do programa (`%LOCALAPPDATA%\Programs\GlazeWM`).
- Registra uma entrada `HKCU:\Software\Microsoft\Windows\CurrentVersion\Run\GlazeWM` que executa o `start_glazewm.ps1` via PowerShell no login do usuário.
- `start_glazewm.ps1` executa a lógica de ocultar a(s) janela(s) da barra de tarefas (`Shell_TrayWnd` e `Shell_SecondaryTrayWnd`) antes de iniciar `glazewm-cli.exe start`, e restaura a barra ao encerrar.

Desfazer a instalação automática (remover auto-start)

- Remova a entrada de inicialização automática manualmente:

```powershell
Remove-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name 'GlazeWM'
```

- Caso precise restaurar a barra de tarefas manualmente (se não tiver sido restaurada automaticamente), execute o script `hide_taskbar_manual.ps1` com o parâmetro adequado ou use o `start_glazewm.ps1` que restaura ao finalizar.

Observações de segurança e permissões

- Os scripts utilizam chamadas à API do Windows (`user32.dll`) para manipular janelas do sistema; execute-os apenas em máquinas nas quais você confia.
- O registro de uma entrada em `HKCU` não requer privilégios administrativos, mas a manipulação de componentes do sistema pode exigir atenção ao antivírus ou políticas de endpoint.

Ajuda adicional

- Arquivo de configuração exemplo: `glazewm\resources\installer-configs\hyperland-like-config.yaml.template` (é copiado para `%USERPROFILE%\.glzr\glazewm\config.yaml` pelo instalador).
- Se preferir não ocultar a barra de tarefas automaticamente, execute o instalador sem `-AutoStart` e adicione manualmente a entrada de inicialização desejada apontando para `glazewm-cli.exe start`.

Arquivos relevantes

- Scripts de instalador: [tools/create_installer.ps1](tools/create_installer.ps1)
- Script que oculta e inicia: [tools/start_glazewm.ps1](tools/start_glazewm.ps1)
- Script utilitário para ocultar manualmente: [tools/hide_taskbar_manual.ps1](tools/hide_taskbar_manual.ps1)
- Template de configuração: [glazewm/resources/installer-configs/hyperland-like-config.yaml.template](glazewm/resources/installer-configs/hyperland-like-config.yaml.template)

Se quiser, posso também:
- Atualizar o instalador para pedir confirmação antes de ocultar a barra;
- Incluir checks adicionais no `create_installer.ps1` para detectar itens conflitantes (por exemplo, Explorer autostart settings);
- Gerar um MSI WiX com uma CustomAction que execute o `start_glazewm.ps1` no primeiro login.

