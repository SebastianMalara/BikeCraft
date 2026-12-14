Unicode true
Target amd64-unicode
Name "BikeCraft"
OutFile "${OUTPUT}"
RequestExecutionLevel user
Icon "${ICON}"
UninstallIcon "${ICON}"
InstallDir "$LOCALAPPDATA\Programs\BikeCraft"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\BikeCraft"
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

Section
    SetOutPath "$INSTDIR"
    File /r "BikeCraft\*"
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    CreateShortcut "$SMPROGRAMS\BikeCraft.lnk" "$INSTDIR\BikeCraft.exe"
    WriteRegStr HKCU "${KEY}" "DisplayName" "BikeCraft"
    WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\BikeCraft.exe"
SectionEnd

Section "Uninstall"
    DeleteRegKey HKCU "${KEY}"
    Delete "$SMPROGRAMS\BikeCraft.lnk"
    !include "remove.nsh"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR\OCCT"
    RMDir "$INSTDIR"
SectionEnd
