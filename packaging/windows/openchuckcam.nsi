; SPDX-License-Identifier: AGPL-3.0-or-later
; The Windows installer of OpenChuckCAM (decision 0718, issue #697; NFR-02, NFR-10, NFR-12).
;
; Per user: no administrator rights, nothing outside the user's own folders and registry keys. One
; installer is built for each release channel (decision 0732): "release" for a release and
; "prerelease" for a nightly build or a release candidate; the two install side by side, each with
; its own identity, folder, shortcut and Settings entry, and an update replaces only its own
; channel's install, in place. The installer makes no network call and the program has no updater.
;
; It is built by `cargo xtask windows-installer build`, which passes every -D define below; run
; `makensis` by hand only with the same defines. The two GUIDs and the two registry names are
; permanent: a released installer never changes them (`cargo xtask windows-installer check` holds
; them to the values in decision 0718).
;
; Defines (all required): CHANNEL (release or prerelease), PRODUCT_VERSION (X.Y.Z),
; PRODUCT_VERSION_4 (X.Y.Z.0), COMMIT_TIME (seconds, the build's commit time), BUILD_LABEL (what
; the Settings entry and the messages call this build), STAGE_DIR (the folder to install),
; MANIFEST (the file list of STAGE_DIR, one path a line), LICENCE_FILE (the page the licence
; step shows), OUT_FILE. Optional: ICON_FILE.

Unicode true
SetCompressor /SOLID lzma
SetDateSave off
RequestExecutionLevel user
ManifestSupportedOS all

!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "WordFunc.nsh"
!include "TextFunc.nsh"
!include "FileFunc.nsh"

!insertmacro VersionCompare
!insertmacro TrimNewLines
!insertmacro GetParent
!insertmacro un.TrimNewLines
!insertmacro un.GetParent

!ifndef CHANNEL
  !error "define CHANNEL as release or prerelease"
!endif
!ifndef PRODUCT_VERSION
  !error "define PRODUCT_VERSION"
!endif

!if "${CHANNEL}" == "release"
  !define DISPLAY_NAME "OpenChuckCAM"
  !define FOLDER_NAME "OpenChuckCAM"
  !define REG_NAME "OpenChuckCAM"
  !define APP_GUID "{BD1B9FE3-9CE0-4780-AF24-760FAD715CA8}"
!else if "${CHANNEL}" == "prerelease"
  !define DISPLAY_NAME "OpenChuckCAM Pre-release"
  !define FOLDER_NAME "OpenChuckCAM Pre-release"
  !define REG_NAME "OpenChuckCAM-Prerelease"
  !define APP_GUID "{145DA40E-DEF6-4D85-9CC6-CD48D6792E45}"
!else
  !error "CHANNEL must be release or prerelease"
!endif

!define SETTINGS_KEY "Software\${REG_NAME}"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_GUID}"
!define MANIFEST_NAME "installed-files.txt"
!define BACKUP_DIR ".update-backup"
; The programs that must be replaceable before anything is changed (an application that is running
; cannot be replaced).
!define PROGRAM_1 "openchuck-ui.exe"
!define PROGRAM_2 "openchuck-cli.exe"
!define PROGRAM_3 "openchuck-step-worker.exe"

Name "${DISPLAY_NAME} ${BUILD_LABEL}"
OutFile "${OUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\${FOLDER_NAME}"
; An update goes where the installed copy is, whatever folder the user chose the first time.
InstallDirRegKey HKCU "${SETTINGS_KEY}" "InstallDir"

VIProductVersion "${PRODUCT_VERSION_4}"
VIAddVersionKey "ProductName" "${DISPLAY_NAME}"
VIAddVersionKey "ProductVersion" "${PRODUCT_VERSION}"
VIAddVersionKey "FileVersion" "${PRODUCT_VERSION}"
VIAddVersionKey "FileDescription" "${DISPLAY_NAME} installer"
VIAddVersionKey "LegalCopyright" "AGPL-3.0-or-later"

!ifdef ICON_FILE
  !define MUI_ICON "${ICON_FILE}"
  !define MUI_UNICON "${ICON_FILE}"
!endif
!define MUI_ABORTWARNING
!define MUI_CUSTOMFUNCTION_ABORT RestoreOnUserAbort

Var Existing        ; the installed copy's folder, or empty
Var OldVersion      ; its version
Var OldTime         ; its commit time
Var OldLabel        ; what it calls itself
Var Failed          ; "1" once the files were touched and the update failed
Var Line

; ---------------------------------------------------------------- the pages

!define MUI_WELCOMEPAGE_TITLE "${DISPLAY_NAME} ${BUILD_LABEL}"
!define MUI_WELCOMEPAGE_TEXT "This installs ${DISPLAY_NAME} for you only; it needs no administrator rights.$\r$\n$\r$\nYour projects, settings, machine profiles, tool library and log are not touched by an installation, an update or a removal.$\r$\n$\r$\nThe installer is not signed, and it makes no network connection."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${LICENCE_FILE}"
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipDirectoryOfAnInstalledCopy
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\${PROGRAM_1}"
!define MUI_FINISHPAGE_RUN_TEXT "Start ${DISPLAY_NAME}"
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

; ---------------------------------------------------------------- helpers

; Writes `$0` to the installer's log, `%TEMP%\<name>-setup.log`: a silent install, which shows no
; message, says there why it stopped.
Function Say
  FileOpen $9 "$TEMP\${REG_NAME}-setup.log" a
  FileSeek $9 0 END
  FileWrite $9 "$0$\r$\n"
  FileClose $9
FunctionEnd

; The loops below read a list of files line by line and stop at the error flag FileRead sets at the
; end of the list. The flag is sticky: a Delete, a Rename or an RMDir that fails sets it too, so
; each loop clears it before FileRead, or one such failure would end the loop with files left.

; Removes the folders above "$INSTDIR\$Line" that are empty, innermost first, and never $INSTDIR
; itself. RMDir without /r leaves a folder that holds anything, so a user's file keeps its folder.
!macro RemoveEmptyFoldersFunction UN
Function ${UN}RemoveEmptyFolders
  StrCpy $7 "$INSTDIR\$Line"
  up:
    ${${UN}GetParent} "$7" $7
    ${If} $7 == ""
    ${OrIf} $7 == "$INSTDIR"
      Return
    ${EndIf}
    RMDir "$7"
    Goto up
FunctionEnd
!macroend
!insertmacro RemoveEmptyFoldersFunction ""
!insertmacro RemoveEmptyFoldersFunction "un."

; Reads the installed copy of this channel, if any.
Function ReadExisting
  ReadRegStr $Existing HKCU "${SETTINGS_KEY}" "InstallDir"
  ReadRegStr $OldVersion HKCU "${SETTINGS_KEY}" "Version"
  ReadRegStr $OldTime HKCU "${SETTINGS_KEY}" "CommitTime"
  ReadRegStr $OldLabel HKCU "${SETTINGS_KEY}" "Label"
  ${If} $Existing != ""
    ${IfNot} ${FileExists} "$Existing\${MANIFEST_NAME}"
      ; The registry names a folder that is gone: nothing to update.
      StrCpy $Existing ""
    ${EndIf}
  ${EndIf}
FunctionEnd

Function SkipDirectoryOfAnInstalledCopy
  ${If} $Existing != ""
    Abort
  ${EndIf}
FunctionEnd

; ---------------------------------------------------------------- the install

Function .onInit
  SetShellVarContext current
  Call ReadExisting
  ${If} $Existing == ""
    Return
  ${EndIf}
  StrCpy $INSTDIR "$Existing"
  !if "${CHANNEL}" == "release"
    ; The Release channel never goes back: an older build may not read what a newer one wrote.
    ${VersionCompare} "$OldVersion" "${PRODUCT_VERSION}" $R0
    ${If} $R0 == 1
      StrCpy $0 "A newer ${DISPLAY_NAME} ($OldVersion) is installed than this installer's ${PRODUCT_VERSION}. This installer will not replace it. To go back, remove the newer one first (Settings, Apps)."
      Call Say
      MessageBox MB_OK|MB_ICONSTOP "$0" /SD IDOK
      SetErrorLevel 3
      Abort
    ${EndIf}
  !else
    ; The Pre-release channel replaces whatever is there, and says which build it replaces. When the
    ; installed build is newer (by commit time) it asks first; a silent install goes on.
    ${If} $OldTime != ""
    ${AndIf} $OldTime > ${COMMIT_TIME}
      StrCpy $0 "The installed ${DISPLAY_NAME} ($OldLabel) is newer than this installer's build (${BUILD_LABEL})."
      Call Say
      MessageBox MB_YESNO|MB_ICONQUESTION "$0$\r$\n$\r$\nReplace it with the older build?" /SD IDYES IDYES +2
      Abort
    ${EndIf}
  !endif
FunctionEnd

; Moves the files the installed copy listed into its backup folder, after putting the list itself in
; the backup. Stops, with the files put back, when a file cannot be moved: an application that is
; running cannot be replaced. Sets $Failed to "1" while files are in the backup.
Function MoveOldAway
  CreateDirectory "$INSTDIR\${BACKUP_DIR}"
  CopyFiles /SILENT "$INSTDIR\${MANIFEST_NAME}" "$INSTDIR\${BACKUP_DIR}\${MANIFEST_NAME}"
  StrCpy $Failed "1"
  FileOpen $8 "$INSTDIR\${MANIFEST_NAME}" r
  loop:
    ClearErrors
    FileRead $8 $Line
    IfErrors closed
    ${TrimNewLines} "$Line" $Line
    ${If} $Line != ""
    ${AndIf} ${FileExists} "$INSTDIR\$Line"
      ${GetParent} "$INSTDIR\${BACKUP_DIR}\$Line" $7
      CreateDirectory "$7"
      ClearErrors
      Rename "$INSTDIR\$Line" "$INSTDIR\${BACKUP_DIR}\$Line"
      IfErrors inuse
    ${EndIf}
    Goto loop
  closed:
  FileClose $8
  Return
  inuse:
  FileClose $8
  StrCpy $0 "${DISPLAY_NAME} cannot be updated now because a file of it is in use: $Line. Close ${DISPLAY_NAME} and run this installer again."
  Call Say
  Call RestoreOld
  MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$0" /SD IDCANCEL IDRETRY retry
  SetErrorLevel 2
  Abort
  retry:
  Call MoveOldAway
FunctionEnd

; Puts every file in the backup folder back where it was, the old list of installed files included,
; and removes the backup folder.
Function RestoreOld
  ${IfNot} ${FileExists} "$INSTDIR\${BACKUP_DIR}"
    Return
  ${EndIf}
  FileOpen $8 "$INSTDIR\${BACKUP_DIR}\${MANIFEST_NAME}" r
  IfErrors gone
  loop:
    ClearErrors
    FileRead $8 $Line
    IfErrors closed
    ${TrimNewLines} "$Line" $Line
    ${If} $Line != ""
    ${AndIf} ${FileExists} "$INSTDIR\${BACKUP_DIR}\$Line"
      Delete "$INSTDIR\$Line"
      ; Its folder may be gone: RemoveNewFiles removes the folders it empties.
      ${GetParent} "$INSTDIR\$Line" $7
      CreateDirectory "$7"
      Rename "$INSTDIR\${BACKUP_DIR}\$Line" "$INSTDIR\$Line"
    ${EndIf}
    Goto loop
  closed:
  FileClose $8
  ; The old list too: a failed update may already have written the new version's list over it, and
  ; the next update or the removal reads that list to know what is installed.
  CopyFiles /SILENT "$INSTDIR\${BACKUP_DIR}\${MANIFEST_NAME}" "$INSTDIR\${MANIFEST_NAME}"
  gone:
  RMDir /r "$INSTDIR\${BACKUP_DIR}"
  StrCpy $Failed ""
FunctionEnd

; Deletes the files the new version's list names, and the folders that leaves empty: what a failed
; update may have written, so only the old install is left. The list is the installer's own copy, in the plug-ins folder.
Function RemoveNewFiles
  FileOpen $8 "$PLUGINSDIR\new-files.txt" r
  IfErrors done
  loop:
    ClearErrors
    FileRead $8 $Line
    IfErrors closed
    ${TrimNewLines} "$Line" $Line
    ${If} $Line != ""
      Delete "$INSTDIR\$Line"
      Call RemoveEmptyFolders
    ${EndIf}
    Goto loop
  closed:
  FileClose $8
  done:
FunctionEnd

; Removes the folders of the replaced version that the new one no longer uses: the update moved their
; files away. The new version's list does not name them, so its removal would leave them, and the
; install folder with them.
Function RemoveOldFolders
  ClearErrors
  FileOpen $8 "$INSTDIR\${BACKUP_DIR}\${MANIFEST_NAME}" r
  IfErrors done
  loop:
    ClearErrors
    FileRead $8 $Line
    IfErrors closed
    ${TrimNewLines} "$Line" $Line
    ${If} $Line != ""
      Call RemoveEmptyFolders
    ${EndIf}
    Goto loop
  closed:
  FileClose $8
  done:
FunctionEnd

Section "Install"
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  CreateDirectory "$INSTDIR"
  StrCpy $Failed ""
  InitPluginsDir
  File "/oname=$PLUGINSDIR\new-files.txt" "${MANIFEST}"
  ${If} $Existing != ""
    DetailPrint "Replacing $OldLabel with ${BUILD_LABEL}"
    StrCpy $0 "Replacing $OldLabel with ${BUILD_LABEL}."
    Call Say
    Call MoveOldAway
  ${EndIf}

  ; The new files. A failure puts the old ones back, so the old install still works.
  SetOverwrite on
  ClearErrors
  File /nonfatal /r "${STAGE_DIR}\*.*"
  File /nonfatal "/oname=${MANIFEST_NAME}" "${MANIFEST}"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  IfErrors writefailed
  Goto written
  writefailed:
  Call RemoveNewFiles
  Call RestoreOld
  StrCpy $0 "The update did not finish: a file could not be written to $INSTDIR. The previous ${DISPLAY_NAME} was put back. Run this installer again."
  Call Say
  MessageBox MB_OK|MB_ICONSTOP "$0" /SD IDOK
  SetErrorLevel 4
  Abort
  written:

  ; Registered last: the registry names an installed copy only once it is complete.
  WriteRegStr HKCU "${SETTINGS_KEY}" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${SETTINGS_KEY}" "Version" "${PRODUCT_VERSION}"
  WriteRegStr HKCU "${SETTINGS_KEY}" "CommitTime" "${COMMIT_TIME}"
  WriteRegStr HKCU "${SETTINGS_KEY}" "Label" "${BUILD_LABEL}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${DISPLAY_NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${BUILD_LABEL}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "OpenChuckCAM"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\${PROGRAM_1}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
  CreateShortCut "$SMPROGRAMS\${DISPLAY_NAME}.lnk" "$INSTDIR\${PROGRAM_1}"

  ; Done: the old version's empty folders and the backup are not needed.
  ${If} $Existing != ""
    Call RemoveOldFolders
  ${EndIf}
  RMDir /r "$INSTDIR\${BACKUP_DIR}"
  StrCpy $Failed ""
SectionEnd

; Any other stop part way (the user cancelled): put the old files back, so the old install still
; works.
Function .onInstFailed
  ${If} $Failed == "1"
    Call RestoreOld
  ${EndIf}
FunctionEnd

Function RestoreOnUserAbort
  ${If} $Failed == "1"
    Call RestoreOld
  ${EndIf}
FunctionEnd

; ---------------------------------------------------------------- the removal

Function un.onInit
  SetShellVarContext current
FunctionEnd

Section "Uninstall"
  SetShellVarContext current
  ; Remove what the installer installed and nothing else: the files its list names, then the
  ; folders that are left empty.
  FileOpen $8 "$INSTDIR\${MANIFEST_NAME}" r
  IfErrors unlisted
  loop:
    ClearErrors
    FileRead $8 $Line
    IfErrors closed
    ${un.TrimNewLines} "$Line" $Line
    ${If} $Line != ""
      Delete "$INSTDIR\$Line"
      Call un.RemoveEmptyFolders
    ${EndIf}
    Goto loop
  closed:
  FileClose $8
  unlisted:
  Delete "$INSTDIR\${MANIFEST_NAME}"
  Delete "$INSTDIR\uninstall.exe"
  RMDir /r "$INSTDIR\${BACKUP_DIR}"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${DISPLAY_NAME}.lnk"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  DeleteRegKey HKCU "${SETTINGS_KEY}"
  MessageBox MB_OK|MB_ICONINFORMATION "${DISPLAY_NAME} was removed. Your projects, settings, machine profiles, tool library and log were left where they are." /SD IDOK
SectionEnd
