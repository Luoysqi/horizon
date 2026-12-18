Option Explicit

Dim shell, fso, folder, exePath
Set shell = CreateObject("WScript.Shell")
Set fso = CreateObject("Scripting.FileSystemObject")

folder = fso.GetParentFolderName(WScript.ScriptFullName)
exePath = fso.BuildPath(folder, "horizon-launcher.exe")

' Keep this build from replacing itself with the official release.
shell.Environment("PROCESS")("HORIZON_LAUNCHER_NO_SELF_UPDATE") = "1"
shell.CurrentDirectory = folder
shell.Run """" & exePath & """", 1, False