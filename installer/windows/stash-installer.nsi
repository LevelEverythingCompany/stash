; Stash Windows Per-User Installer (NSIS)
; Installs Stash.exe and its companion stash-mcp.exe cleanly into $LOCALAPPDATA\Programs\Stash
; without requiring Administrator privileges.
;
; Safe Uninstall Design:
; - Keeps the user's private notebook and daily backups by default so reinstalling or updating
;   never loses memories.
; - Offers an explicitly UNTICKED "Also delete my notebook" checkbox on a plain-English uninstall
;   options page, accompanied by a clear warning and confirmation prompt.
; - Never recursively wipes user directories; removes only Stash's own notebook files.

!include "MUI2.nsh"
!include "nsDialogs.nsh"
!include "LogicLib.nsh"
!include "FileFunc.nsh"
!include "TextFunc.nsh"
!insertmacro un.TrimNewLines

!define APP_NAME "Stash"
!define APP_VERSION "0.1.0"
!define APP_PUBLISHER "The Level Everything Company"
!define APP_EXE "Stash.exe"
!define MCP_EXE "stash-mcp.exe"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\StashMemory"
!define DEFAULT_DATA_DIR "$LOCALAPPDATA\StashMemory\Stash\data"

Var UnDialog
Var UnKeepInfoLabel
Var UnDeleteNotebookCheckbox
Var UnWarningLabel
Var DeleteNotebookOnUninstall
Var CustomNotebookDir
Var CustomPointerHandle

Name "${APP_NAME} ${APP_VERSION}"
OutFile "..\..\target\release\bundle\nsis\Stash_${APP_VERSION}_x64-setup.exe"
InstallDir "$LOCALAPPDATA\Programs\${APP_NAME}"
InstallDirRegKey HKCU "${UNINSTALL_KEY}" "InstallLocation"
RequestExecutionLevel user
Unicode true
SetCompressor /SOLID lzma

; Set only by a signed build (see scripts/sign.mjs). Any signing error stops the build.
!ifdef SIGN_SCRIPT
  !addplugindir /x86-unicode "${SIGNED_PLUGINS}"
  !uninstfinalize 'node "${SIGN_SCRIPT}" "%1"' = 0
  !finalize 'node "${SIGN_SCRIPT}" "%1"' = 0
!endif

!define MUI_ICON "..\..\src-tauri\icons\icon.ico"
!define MUI_UNICON "..\..\src-tauri\icons\icon.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Open Stash now"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
UninstPage custom un.NotebookChoicePageCreate un.NotebookChoicePageLeave
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

!macro DeleteStashFilesInFolder FOLDER_PATH
  Push "${FOLDER_PATH}\Notes"
  Call un.DeleteNotesTree
  Push "${FOLDER_PATH}\Skills"
  Call un.DeleteNotesTree
  ; Interrupted imports/recovery retain an original Notes tree for safety.
  Push "${FOLDER_PATH}"
  Call un.DeleteRetainedNotesTrees
  Delete "${FOLDER_PATH}\backups\notebook-*.db"
  ; Half-written backups left by a crash hold the same text.
  Delete "${FOLDER_PATH}\backups\notebook-*.tmp"
  Delete "${FOLDER_PATH}\backups\notebook-*.tmp-journal"
  Delete "${FOLDER_PATH}\backups\pre-rename-backup-*.db"
  Delete "${FOLDER_PATH}\.stash-notebook-*.tmp"
  RMDir "${FOLDER_PATH}\backups"
  Delete "${FOLDER_PATH}\stash-notebook.db"
  Delete "${FOLDER_PATH}\stash-notebook.db-wal"
  Delete "${FOLDER_PATH}\stash-notebook.db-shm"
  Delete "${FOLDER_PATH}\stash-notebook.damaged-*.db"
  Delete "${FOLDER_PATH}\stash-notebook.damaged-*.db-wal"
  Delete "${FOLDER_PATH}\stash-notebook.damaged-*.db-shm"
  Delete "${FOLDER_PATH}\data-location.json"
  Delete "${FOLDER_PATH}\data-location.txt"
  RMDir "${FOLDER_PATH}"
!macroend

; Remove only the selected notebook tree, never follow junctions or symlinks.
; The explicit erase option is the only caller; normal uninstall never calls this.
Function un.DeleteNotesTree
  Exch $0
  Push $1
  Push $2
  Push $3
  Push $4
  System::Call 'kernel32::GetFileAttributesW(w r0) i .r4'
  ${If} $4 != -1
    IntOp $4 $4 & 0x400
    ${If} $4 == 0
      FindFirst $1 $2 "$0\*"
      ${DoWhile} $2 != ""
        ${If} $2 != "."
        ${AndIf} $2 != ".."
          System::Call 'kernel32::GetFileAttributesW(w "$0\$2") i .r3'
          IntOp $3 $3 & 0x10
          ${If} $3 != 0
            Push "$0\$2"
            Call un.DeleteNotesTree
          ${Else}
            Delete "$0\$2"
          ${EndIf}
        ${EndIf}
        FindNext $1 $2
      ${Loop}
      FindClose $1
    ${EndIf}
    RMDir "$0"
  ${EndIf}
  Pop $4
  Pop $3
  Pop $2
  Pop $1
  Pop $0
FunctionEnd

!macro DeleteRetainedNotesKind KIND
  FindFirst $1 $2 "$0\.notes-${KIND}-????????-????-????-????-????????????"
  ${DoWhile} $2 != ""
    ; These are the app's uniquely named import/recovery staging trees.
    Push "$0\$2"
    Call un.DeleteNotesTree
    FindNext $1 $2
  ${Loop}
  FindClose $1
!macroend

Function un.DeleteRetainedNotesTrees
  Exch $0
  Push $1
  Push $2
  !insertmacro DeleteRetainedNotesKind "previous"
  !insertmacro DeleteRetainedNotesKind "incoming"
  !insertmacro DeleteRetainedNotesKind "interrupted"
  Pop $2
  Pop $1
  Pop $0
FunctionEnd

; Stash draws its window with Microsoft Edge WebView2, which Windows 11 includes.
; Without it the app cannot open, so say so in plain words before installing.
!define WEBVIEW2_CLIENT "Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
Function .onInit
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\${WEBVIEW2_CLIENT}" "pv"
  ${If} $0 == ""
  ${OrIf} $0 == "0.0.0.0"
    ReadRegStr $0 HKCU "Software\${WEBVIEW2_CLIENT}" "pv"
  ${EndIf}
  ${If} $0 == ""
  ${OrIf} $0 == "0.0.0.0"
    MessageBox MB_OK|MB_ICONINFORMATION "Stash needs the free Microsoft Edge WebView2 Runtime, and this computer does not seem to have it.$\r$\n$\r$\nYou can install Stash now, but it will not open until you also install WebView2 from Microsoft's website." /SD IDOK
  ${EndIf}
FunctionEnd

Function un.onInit
  ; Safe default: NEVER delete the user's notebook unless they explicitly tick the box.
  StrCpy $DeleteNotebookOnUninstall ${BST_UNCHECKED}
FunctionEnd

Function un.NotebookChoicePageCreate
  !insertmacro MUI_HEADER_TEXT "Your Saved Notebook" "Uninstalling keeps your memories safe by default."

  nsDialogs::Create 1018
  Pop $UnDialog
  ${If} $UnDialog == error
    Abort
  ${EndIf}

  ${NSD_CreateLabel} 0 4u 100% 28u "By default, uninstalling Stash removes only the app and keeps your private notebook and daily safety backups on this computer. If you install Stash again later, your memories will still be waiting for you."
  Pop $UnKeepInfoLabel

  ${NSD_CreateCheckbox} 0 40u 100% 14u "Also delete my notebook"
  Pop $UnDeleteNotebookCheckbox
  ${NSD_SetState} $UnDeleteNotebookCheckbox $DeleteNotebookOnUninstall

  ${NSD_CreateLabel} 14u 58u 95% 48u "Plain warning: Only tick this box if you want to permanently erase every saved memory, long note, project, task, skill, forgotten note, handoff, lesson, and daily backup in this notebook. This cannot be undone. Files in your Capture inbox folder stay."
  Pop $UnWarningLabel

  nsDialogs::Show
FunctionEnd

Function un.NotebookChoicePageLeave
  ${NSD_GetState} $UnDeleteNotebookCheckbox $DeleteNotebookOnUninstall
  ${If} $DeleteNotebookOnUninstall == ${BST_CHECKED}
    IfSilent done_confirm
    MessageBox MB_YESNO|MB_ICONEXCLAMATION|MB_DEFBUTTON2 "Are you sure you want to permanently delete your Stash notebook and daily safety backups?$\r$\n$\r$\nChoose No if you might want your memories back later." IDYES done_confirm
      ; User chose No — untick the checkbox and stay on this page safely
      StrCpy $DeleteNotebookOnUninstall ${BST_UNCHECKED}
      ${NSD_SetState} $UnDeleteNotebookCheckbox ${BST_UNCHECKED}
      Abort
    done_confirm:
  ${EndIf}
FunctionEnd

Section "Stash (Required)" SecMain
  SectionIn RO
  SetOutPath "$INSTDIR"

  ; Install main desktop app and native AI connector binary side by side
  File "/oname=${APP_EXE}" "..\..\target\release\installer-files\stash-desktop.exe"
  File "/oname=${MCP_EXE}" "..\..\target\release\installer-files\stash-mcp.exe"

  File "/oname=LICENSE.txt" "..\..\LICENSE"
  File "..\..\target\release\THIRD-PARTY-NOTICES.txt"

  ; Write uninstaller
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  ; Start Menu shortcut (explicitly pointing to our own native app and icon)
  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\Uninstall ${APP_NAME}.lnk" "$INSTDIR\Uninstall.exe" "" "$INSTDIR\Uninstall.exe" 0

  ; Register in Windows Apps & Features (current user)
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${APP_NAME} — Friendly AI Memory"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\${APP_EXE}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  Delete "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\Uninstall ${APP_NAME}.lnk"
  RMDir "$SMPROGRAMS\${APP_NAME}"

  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\${MCP_EXE}"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\THIRD-PARTY-NOTICES.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"

  DeleteRegKey HKCU "${UNINSTALL_KEY}"

  ; Only delete the user's notebook if they explicitly ticked "Also delete my notebook"
  ${If} $DeleteNotebookOnUninstall == ${BST_CHECKED}
    ; If the user chose a custom folder in Settings, clean Stash's own notebook files there too
    ${If} ${FileExists} "${DEFAULT_DATA_DIR}\data-location.txt"
      ClearErrors
      FileOpen $CustomPointerHandle "${DEFAULT_DATA_DIR}\data-location.txt" r
      ${IfNot} ${Errors}
        ; Written as UTF-16 so folder names in any language are found.
        FileReadUTF16LE $CustomPointerHandle $CustomNotebookDir
        FileClose $CustomPointerHandle
        ${un.TrimNewLines} $CustomNotebookDir $CustomNotebookDir
        ${If} $CustomNotebookDir != ""
          !insertmacro DeleteStashFilesInFolder "$CustomNotebookDir"
        ${EndIf}
      ${EndIf}
    ${EndIf}

    !insertmacro DeleteStashFilesInFolder "${DEFAULT_DATA_DIR}"
    RMDir "$LOCALAPPDATA\StashMemory\Stash"
    RMDir "$LOCALAPPDATA\StashMemory"
  ${EndIf}
SectionEnd
