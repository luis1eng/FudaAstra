; FudaAstra installer for Windows (NSIS 3)
; Build from the installer folder: makensis -DVERSION=1.0.0 -DSRC=..\dist\FudaAstra fudaastra.nsi
Unicode true
ManifestDPIAware true
SetCompressor /SOLID lzma
RequestExecutionLevel user

!ifndef VERSION
  !define VERSION "1.0.0"
!endif
!ifndef SRC
  !define SRC "..\dist\FudaAstra"
!endif
!ifndef OUT
  !define OUT "..\dist\FudaAstra-${VERSION}-setup.exe"
!endif

!define NAME "FudaAstra"
!define EXE "FudaAstra.exe"
!define UNINST "Software\Microsoft\Windows\CurrentVersion\Uninstall\FudaAstra"
!define REG "Software\FudaAstra"

Name "${NAME}"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\FudaAstra"
InstallDirRegKey HKCU "${REG}" "InstallDir"
BrandingText "${NAME} ${VERSION}"

Var DataDir
Var DataDefault

!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "FileFunc.nsh"
!define MUI_ICON "..\assets\icon.ico"
!define MUI_UNICON "..\assets\icon.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXE}"

!insertmacro MUI_PAGE_DIRECTORY
; Second directory page: the data folder
!define MUI_PAGE_HEADER_TEXT "$(DataTitle)"
!define MUI_PAGE_HEADER_SUBTEXT "$(DataSub)"
!define MUI_DIRECTORYPAGE_TEXT_TOP "$(DataTop)"
!define MUI_DIRECTORYPAGE_TEXT_DESTINATION "$(DataLabel)"
!define MUI_DIRECTORYPAGE_VARIABLE $DataDir
!define MUI_PAGE_CUSTOMFUNCTION_PRE DataPre
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE DataLeave
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!define MUI_UNCONFIRMPAGE_TEXT_TOP "$(UnTop)"
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Spanish"
!insertmacro MUI_LANGUAGE "PortugueseBR"
!insertmacro MUI_LANGUAGE "French"
!insertmacro MUI_LANGUAGE "German"
!insertmacro MUI_LANGUAGE "Italian"
!insertmacro MUI_LANGUAGE "Russian"
!insertmacro MUI_LANGUAGE "Indonesian"
!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "Japanese"

LangString DataTitle ${LANG_ENGLISH} "Data folder"
LangString DataTitle ${LANG_SPANISH} "Carpeta de datos"
LangString DataTitle ${LANG_PORTUGUESEBR} "Pasta de dados"
LangString DataTitle ${LANG_FRENCH} "Dossier des données"
LangString DataTitle ${LANG_GERMAN} "Datenordner"
LangString DataTitle ${LANG_ITALIAN} "Cartella dei dati"
LangString DataTitle ${LANG_RUSSIAN} "Папка данных"
LangString DataTitle ${LANG_INDONESIAN} "Folder data"
LangString DataTitle ${LANG_SIMPCHINESE} "数据文件夹"
LangString DataTitle ${LANG_JAPANESE} "データフォルダー"
LangString DataSub ${LANG_ENGLISH} "Where FudaAstra keeps its settings, library, covers and lyrics."
LangString DataSub ${LANG_SPANISH} "Dónde guarda FudaAstra sus ajustes, la biblioteca, las portadas y las letras."
LangString DataSub ${LANG_PORTUGUESEBR} "Onde o FudaAstra guarda as configurações, a biblioteca, as capas e as letras."
LangString DataSub ${LANG_FRENCH} "L’endroit où FudaAstra garde ses réglages, sa bibliothèque, les pochettes et les paroles."
LangString DataSub ${LANG_GERMAN} "Hier speichert FudaAstra Einstellungen, Mediathek, Cover und Songtexte."
LangString DataSub ${LANG_ITALIAN} "Dove FudaAstra salva impostazioni, libreria, copertine e testi."
LangString DataSub ${LANG_RUSSIAN} "Здесь FudaAstra хранит настройки, медиатеку, обложки и тексты."
LangString DataSub ${LANG_INDONESIAN} "Tempat FudaAstra menyimpan pengaturan, pustaka, sampul, dan lirik."
LangString DataSub ${LANG_SIMPCHINESE} "FudaAstra 存放设置、音乐库、封面和歌词的位置。"
LangString DataSub ${LANG_JAPANESE} "FudaAstra が設定、ライブラリ、ジャケット、歌詞を保存する場所です。"
LangString DataTop ${LANG_ENGLISH} "FudaAstra will keep its data in this folder. Your music is not copied or moved. Data from an earlier version is moved here. Uninstalling FudaAstra deletes this data."
LangString DataTop ${LANG_SPANISH} "FudaAstra guardará sus datos en esta carpeta. Tu música no se copia ni se mueve. Si ya tenías datos de una versión anterior, se pasan aquí. Al desinstalar FudaAstra, estos datos se borran."
LangString DataTop ${LANG_PORTUGUESEBR} "O FudaAstra guardará os dados nesta pasta. Suas músicas não são copiadas nem movidas. Os dados de uma versão anterior são trazidos para cá. Ao desinstalar o FudaAstra, esses dados são apagados."
LangString DataTop ${LANG_FRENCH} "FudaAstra gardera ses données dans ce dossier. Votre musique n’est ni copiée ni déplacée. Les données d’une version précédente sont déplacées ici. La désinstallation de FudaAstra supprime ces données."
LangString DataTop ${LANG_GERMAN} "FudaAstra speichert seine Daten in diesem Ordner. Deine Musik wird weder kopiert noch verschoben. Daten einer früheren Version werden hierher übernommen. Beim Deinstallieren von FudaAstra werden diese Daten gelöscht."
LangString DataTop ${LANG_ITALIAN} "FudaAstra salverà i dati in questa cartella. La tua musica non viene copiata né spostata. I dati di una versione precedente vengono spostati qui. Disinstallando FudaAstra, questi dati vengono eliminati."
LangString DataTop ${LANG_RUSSIAN} "FudaAstra будет хранить данные в этой папке. Ваша музыка не копируется и не перемещается. Данные прежней версии переносятся сюда. При удалении FudaAstra эти данные стираются."
LangString DataTop ${LANG_INDONESIAN} "FudaAstra akan menyimpan datanya di folder ini. Musikmu tidak disalin atau dipindah. Data dari versi sebelumnya dipindah ke sini. Menghapus FudaAstra juga menghapus data ini."
LangString DataTop ${LANG_SIMPCHINESE} "FudaAstra 会把数据存放在这个文件夹里。你的音乐不会被复制或移动。旧版本的数据会移到这里。卸载 FudaAstra 时会删除这些数据。"
LangString DataTop ${LANG_JAPANESE} "FudaAstra はこのフォルダーにデータを保存します。音楽はコピーも移動もされません。以前のバージョンのデータはここに移されます。FudaAstra をアンインストールすると、このデータは削除されます。"
LangString DataLabel ${LANG_ENGLISH} "Data folder"
LangString DataLabel ${LANG_SPANISH} "Carpeta de datos"
LangString DataLabel ${LANG_PORTUGUESEBR} "Pasta de dados"
LangString DataLabel ${LANG_FRENCH} "Dossier des données"
LangString DataLabel ${LANG_GERMAN} "Datenordner"
LangString DataLabel ${LANG_ITALIAN} "Cartella dei dati"
LangString DataLabel ${LANG_RUSSIAN} "Папка данных"
LangString DataLabel ${LANG_INDONESIAN} "Folder data"
LangString DataLabel ${LANG_SIMPCHINESE} "数据文件夹"
LangString DataLabel ${LANG_JAPANESE} "データフォルダー"
LangString DataNotEmpty ${LANG_ENGLISH} "That folder already has other files. To keep them apart, FudaAstra will use a new folder inside it:$\r$\n$\r$\n"
LangString DataNotEmpty ${LANG_SPANISH} "Esa carpeta ya tiene otros archivos. Para no mezclarlos, FudaAstra usará una carpeta nueva dentro de ella:$\r$\n$\r$\n"
LangString DataNotEmpty ${LANG_PORTUGUESEBR} "Essa pasta já tem outros arquivos. Para não misturá-los, o FudaAstra usará uma pasta nova dentro dela:$\r$\n$\r$\n"
LangString DataNotEmpty ${LANG_FRENCH} "Ce dossier contient déjà d’autres fichiers. Pour ne pas les mélanger, FudaAstra utilisera un nouveau dossier à l’intérieur :$\r$\n$\r$\n"
LangString DataNotEmpty ${LANG_GERMAN} "Dieser Ordner enthält schon andere Dateien. Damit nichts vermischt wird, nutzt FudaAstra einen neuen Ordner darin:$\r$\n$\r$\n"
LangString DataNotEmpty ${LANG_ITALIAN} "Quella cartella contiene già altri file. Per non mescolarli, FudaAstra userà una nuova cartella al suo interno:$\r$\n$\r$\n"
LangString DataNotEmpty ${LANG_RUSSIAN} "В этой папке уже есть другие файлы. Чтобы их не смешивать, FudaAstra создаст внутри новую папку:$\r$\n$\r$\n"
LangString DataNotEmpty ${LANG_INDONESIAN} "Folder itu sudah berisi file lain. Agar tidak tercampur, FudaAstra akan memakai folder baru di dalamnya:$\r$\n$\r$\n"
LangString DataNotEmpty ${LANG_SIMPCHINESE} "这个文件夹里已经有其他文件。为避免混在一起，FudaAstra 会在其中使用一个新文件夹：$\r$\n$\r$\n"
LangString DataNotEmpty ${LANG_JAPANESE} "そのフォルダーには他のファイルがあります。混ざらないように、FudaAstra はその中に新しいフォルダーを使います：$\r$\n$\r$\n"
LangString DataNoWrite ${LANG_ENGLISH} "FudaAstra cannot write to that folder. Please choose another one."
LangString DataNoWrite ${LANG_SPANISH} "FudaAstra no puede escribir en esa carpeta. Elige otra."
LangString DataNoWrite ${LANG_PORTUGUESEBR} "O FudaAstra não consegue gravar nessa pasta. Escolha outra."
LangString DataNoWrite ${LANG_FRENCH} "FudaAstra ne peut pas écrire dans ce dossier. Choisissez-en un autre."
LangString DataNoWrite ${LANG_GERMAN} "FudaAstra kann in diesen Ordner nicht schreiben. Wähle einen anderen."
LangString DataNoWrite ${LANG_ITALIAN} "FudaAstra non può scrivere in quella cartella. Scegline un’altra."
LangString DataNoWrite ${LANG_RUSSIAN} "FudaAstra не может записывать в эту папку. Выберите другую."
LangString DataNoWrite ${LANG_INDONESIAN} "FudaAstra tidak bisa menulis ke folder itu. Pilih folder lain."
LangString DataNoWrite ${LANG_SIMPCHINESE} "FudaAstra 无法写入那个文件夹。请选择其他文件夹。"
LangString DataNoWrite ${LANG_JAPANESE} "FudaAstra はそのフォルダーに書き込めません。別のフォルダーを選んでください。"
LangString UnTop ${LANG_ENGLISH} "FudaAstra will be removed and all its data deleted: settings, library, history, covers and saved lyrics. Your music is not touched."
LangString UnTop ${LANG_SPANISH} "Se quitará FudaAstra y se borrarán todos sus datos: ajustes, biblioteca, historial, portadas y letras guardadas. Tu música no se toca."
LangString UnTop ${LANG_PORTUGUESEBR} "O FudaAstra será removido e todos os dados apagados: configurações, biblioteca, histórico, capas e letras salvas. Suas músicas não são tocadas."
LangString UnTop ${LANG_FRENCH} "FudaAstra sera supprimé avec toutes ses données : réglages, bibliothèque, historique, pochettes et paroles enregistrées. Votre musique n’est pas touchée."
LangString UnTop ${LANG_GERMAN} "FudaAstra wird entfernt und alle Daten gelöscht: Einstellungen, Mediathek, Verlauf, Cover und gespeicherte Songtexte. Deine Musik bleibt unberührt."
LangString UnTop ${LANG_ITALIAN} "FudaAstra verrà rimosso e tutti i suoi dati eliminati: impostazioni, libreria, cronologia, copertine e testi salvati. La tua musica non viene toccata."
LangString UnTop ${LANG_RUSSIAN} "FudaAstra будет удалён вместе со всеми данными: настройками, медиатекой, историей, обложками и сохранёнными текстами. Ваша музыка не затрагивается."
LangString UnTop ${LANG_INDONESIAN} "FudaAstra akan dihapus beserta semua datanya: pengaturan, pustaka, riwayat, sampul, dan lirik tersimpan. Musikmu tidak disentuh."
LangString UnTop ${LANG_SIMPCHINESE} "将移除 FudaAstra 并删除它的所有数据：设置、音乐库、历史、封面和保存的歌词。你的音乐不会受影响。"
LangString UnTop ${LANG_JAPANESE} "FudaAstra を削除し、設定、ライブラリ、履歴、ジャケット、保存した歌詞などのデータをすべて消去します。音楽には触れません。"

; "Open with" for audio files, without becoming the default player. Per-user (HKCU), no admin rights
!define PROGID "FudaAstra.Audio"
!macro AssocExt EXT
  WriteRegStr HKCU "Software\Classes\.${EXT}\OpenWithProgids" "${PROGID}" ""
  WriteRegStr HKCU "Software\Classes\Applications\${EXE}\SupportedTypes" ".${EXT}" ""
!macroend
!macro UnassocExt EXT
  DeleteRegValue HKCU "Software\Classes\.${EXT}\OpenWithProgids" "${PROGID}"
  ; Only removed if empty, so other programs' entries stay
  DeleteRegKey /ifempty HKCU "Software\Classes\.${EXT}\OpenWithProgids"
  DeleteRegKey /ifempty HKCU "Software\Classes\.${EXT}"
!macroend

VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=${LANG_ENGLISH} "ProductName" "${NAME}"
VIAddVersionKey /LANG=${LANG_ENGLISH} "FileDescription" "${NAME} Setup"
VIAddVersionKey /LANG=${LANG_ENGLISH} "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=${LANG_ENGLISH} "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=${LANG_ENGLISH} "CompanyName" "luis1eng"
VIAddVersionKey /LANG=${LANG_ENGLISH} "LegalCopyright" "Copyright (C) 2026 luis1eng. GPL-3.0"

; Deletes only the files FudaAstra writes, and the folder if it ends up empty
!macro DeleteData DIR
  Delete "${DIR}\settings.json"
  Delete "${DIR}\settings.*.tmp"
  Delete "${DIR}\settings.json.corrupt"
  Delete "${DIR}\library.json"
  Delete "${DIR}\library.*.tmp"
  Delete "${DIR}\library.json.corrupt"
  Delete "${DIR}\history.json"
  Delete "${DIR}\history.*.tmp"
  Delete "${DIR}\history.json.corrupt"
  Delete "${DIR}\session.json"
  Delete "${DIR}\session.*.tmp"
  Delete "${DIR}\session.json.corrupt"
  Delete "${DIR}\positions.json"
  Delete "${DIR}\positions.*.tmp"
  Delete "${DIR}\positions.json.corrupt"
  Delete "${DIR}\lyrics.json"
  Delete "${DIR}\lyrics.*.tmp"
  Delete "${DIR}\lyrics.json.corrupt"
  Delete "${DIR}\playlists.json"
  Delete "${DIR}\playlists.*.tmp"
  Delete "${DIR}\playlists.json.corrupt"
  Delete "${DIR}\ajustes.json"
  Delete "${DIR}\ajustes.*.tmp"
  Delete "${DIR}\ajustes.json.corrupt"
  Delete "${DIR}\biblioteca.json"
  Delete "${DIR}\biblioteca.*.tmp"
  Delete "${DIR}\biblioteca.json.corrupt"
  Delete "${DIR}\historial.json"
  Delete "${DIR}\historial.*.tmp"
  Delete "${DIR}\historial.json.corrupt"
  Delete "${DIR}\sesion.json"
  Delete "${DIR}\sesion.*.tmp"
  Delete "${DIR}\sesion.json.corrupt"
  Delete "${DIR}\posiciones.json"
  Delete "${DIR}\posiciones.*.tmp"
  Delete "${DIR}\posiciones.json.corrupt"
  Delete "${DIR}\letras.json"
  Delete "${DIR}\letras.*.tmp"
  Delete "${DIR}\letras.json.corrupt"
  Delete "${DIR}\window.ron"
  Delete "${DIR}\ventana.ron"
  Delete "${DIR}\.write-test-*"
  Delete "${DIR}\.prueba-*"
  RMDir /r "${DIR}\covers"
  RMDir /r "${DIR}\portadas"
  RMDir "${DIR}"
!macroend

Function MoveData
  Exch $0 ; previous folder
  ${If} $0 == $DataDir
  ${OrIf} $0 == ""
    Pop $0
    Return
  ${EndIf}
  ${If} ${FileExists} "$0\settings.json"
  ${OrIf} ${FileExists} "$0\ajustes.json"
    ${IfNot} ${FileExists} "$DataDir\settings.json"
    ${AndIfNot} ${FileExists} "$DataDir\ajustes.json"
      DetailPrint "$(DataTitle): $0 -> $DataDir"
      CopyFiles /SILENT "$0\settings.json" "$DataDir"
      CopyFiles /SILENT "$0\library.json" "$DataDir"
      CopyFiles /SILENT "$0\history.json" "$DataDir"
      CopyFiles /SILENT "$0\session.json" "$DataDir"
      CopyFiles /SILENT "$0\positions.json" "$DataDir"
      CopyFiles /SILENT "$0\lyrics.json" "$DataDir"
      CopyFiles /SILENT "$0\playlists.json" "$DataDir"
      CopyFiles /SILENT "$0\ajustes.json" "$DataDir"
      CopyFiles /SILENT "$0\biblioteca.json" "$DataDir"
      CopyFiles /SILENT "$0\historial.json" "$DataDir"
      CopyFiles /SILENT "$0\sesion.json" "$DataDir"
      CopyFiles /SILENT "$0\posiciones.json" "$DataDir"
      CopyFiles /SILENT "$0\letras.json" "$DataDir"
      CopyFiles /SILENT "$0\window.ron" "$DataDir"
      CopyFiles /SILENT "$0\ventana.ron" "$DataDir"
      ${If} ${FileExists} "$0\covers\*.*"
        CreateDirectory "$DataDir\covers"
        CopyFiles /SILENT "$0\covers\*.*" "$DataDir\covers"
      ${EndIf}
      ${If} ${FileExists} "$0\portadas\*.*"
        CreateDirectory "$DataDir\portadas"
        CopyFiles /SILENT "$0\portadas\*.*" "$DataDir\portadas"
      ${EndIf}
      ; The originals go only if the copy is complete
      ${If} ${FileExists} "$DataDir\settings.json"
      ${OrIf} ${FileExists} "$DataDir\ajustes.json"
        !insertmacro DeleteData "$0"
      ${EndIf}
    ${EndIf}
  ${EndIf}
  Pop $0
FunctionEnd

Function DataPre
  ${If} $DataDir == ""
  ${OrIf} $DataDir == $DataDefault
    StrCpy $DataDefault "$INSTDIR\Data"
    StrCpy $DataDir $DataDefault
  ${EndIf}
FunctionEnd

; A folder with other files gets a subfolder, so uninstalling touches nothing else
Function DataOwn
  ${If} ${FileExists} "$DataDir\*.*"
  ${AndIfNot} ${FileExists} "$DataDir\settings.json"
  ${AndIfNot} ${FileExists} "$DataDir\ajustes.json"
    FindFirst $0 $1 "$DataDir\*.*"
    StrCpy $2 0
    ${DoWhile} $1 != ""
      ${If} $1 != "."
      ${AndIf} $1 != ".."
        StrCpy $2 1
      ${EndIf}
      FindNext $0 $1
    ${Loop}
    FindClose $0
    ${If} $2 == 1
      StrCpy $DataDir "$DataDir\FudaAstra data"
      ${IfNot} ${Silent}
        MessageBox MB_OK|MB_ICONINFORMATION "$(DataNotEmpty)$DataDir"
      ${EndIf}
    ${EndIf}
  ${EndIf}
FunctionEnd

Function DataLeave
  Call DataOwn
  ClearErrors
  CreateDirectory "$DataDir"
  FileOpen $0 "$DataDir\.write-test-setup" w
  ${If} ${Errors}
    MessageBox MB_OK|MB_ICONEXCLAMATION "$(DataNoWrite)"
    Abort
  ${EndIf}
  FileClose $0
  Delete "$DataDir\.write-test-setup"
FunctionEnd

; Data folder: the previous install's, or /DATA=folder
Function .onInit
  ReadRegStr $DataDir HKCU "${REG}" "DataDir"
  ; Before 1.0.0 the default folder was called Datos
  ${If} $DataDir == "$INSTDIR\Datos"
    StrCpy $DataDir "$INSTDIR\Data"
  ${EndIf}
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/DATA=" $1
  ${IfNot} ${Errors}
  ${AndIf} $1 != ""
    StrCpy $DataDir $1
  ${EndIf}
FunctionEnd

Section "FudaAstra"
  SetOutPath "$INSTDIR"
  ${If} ${FileExists} "$INSTDIR\${EXE}"
    nsExec::Exec '"$INSTDIR\${EXE}" --quit'
    Sleep 2500
    nsExec::Exec 'taskkill /F /IM ${EXE}'
  ${EndIf}
  File "${SRC}\${EXE}"
  Delete "$INSTDIR\LEEME.txt"
  File "${SRC}\README.txt"
  File "${SRC}\LICENSE.txt"
  File "${SRC}\THIRD-PARTY-LICENSES.txt"
  SetOutPath "$INSTDIR\mpv"
  File "${SRC}\mpv\mpv.exe"
  File "${SRC}\mpv\LICENSE-mpv.txt"
  File "${SRC}\mpv\GPL-2.0.txt"
  File "${SRC}\mpv\GPL-3.0.txt"
  SetOutPath "$INSTDIR"
  ; data.txt tells FudaAstra.exe where its data is
  ${If} ${Silent}
    ${If} $DataDir == ""
      StrCpy $DataDir "$INSTDIR\Data"
    ${EndIf}
    Call DataOwn
  ${EndIf}
  ${If} $DataDir == "$INSTDIR\Data"
  ${AndIf} ${FileExists} "$INSTDIR\Datos\*.*"
  ${AndIfNot} ${FileExists} "$INSTDIR\Data\*.*"
    Rename "$INSTDIR\Datos" "$INSTDIR\Data"
  ${EndIf}
  CreateDirectory "$DataDir"
  Delete "$INSTDIR\datos.txt"
  Delete "$INSTDIR\data.txt"
  FileOpen $0 "$INSTDIR\data.txt" w
  FileWriteWord $0 0xFEFF
  FileWriteUTF16LE $0 "$DataDir"
  FileClose $0
  ReadRegStr $1 HKCU "${REG}" "DataDir"
  Push $1
  Call MoveData
  Push "$APPDATA\FudaAstra"
  Call MoveData
  WriteRegStr HKCU "${REG}" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${REG}" "DataDir" "$DataDir"
  Delete "$INSTDIR\Desinstalar FudaAstra.exe"
  WriteUninstaller "$INSTDIR\Uninstall FudaAstra.exe"
  CreateShortcut "$SMPROGRAMS\FudaAstra.lnk" "$INSTDIR\${EXE}"
  WriteRegStr HKCU "${UNINST}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${UNINST}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINST}" "DisplayIcon" "$INSTDIR\${EXE}"
  WriteRegStr HKCU "${UNINST}" "Publisher" "luis1eng"
  WriteRegStr HKCU "${UNINST}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST}" "URLInfoAbout" "https://github.com/luis1eng"
  WriteRegStr HKCU "${UNINST}" "UninstallString" '"$INSTDIR\Uninstall FudaAstra.exe"'
  WriteRegDWORD HKCU "${UNINST}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST}" "NoRepair" 1
  WriteRegStr HKCU "Software\Classes\${PROGID}" "" "Audio (FudaAstra)"
  WriteRegStr HKCU "Software\Classes\${PROGID}\DefaultIcon" "" "$INSTDIR\${EXE},0"
  WriteRegStr HKCU "Software\Classes\${PROGID}\shell\open" "MultiSelectModel" "Player"
  WriteRegStr HKCU "Software\Classes\${PROGID}\shell\open\command" "" '"$INSTDIR\${EXE}" "%1"'
  WriteRegStr HKCU "Software\Classes\Applications\${EXE}" "FriendlyAppName" "${NAME}"
  WriteRegStr HKCU "Software\Classes\Applications\${EXE}\shell\open" "MultiSelectModel" "Player"
  WriteRegStr HKCU "Software\Classes\Applications\${EXE}\shell\open\command" "" '"$INSTDIR\${EXE}" "%1"'
  !insertmacro AssocExt "mp3"
  !insertmacro AssocExt "mp2"
  !insertmacro AssocExt "m4a"
  !insertmacro AssocExt "m4b"
  !insertmacro AssocExt "aac"
  !insertmacro AssocExt "alac"
  !insertmacro AssocExt "flac"
  !insertmacro AssocExt "wav"
  !insertmacro AssocExt "wave"
  !insertmacro AssocExt "w64"
  !insertmacro AssocExt "aif"
  !insertmacro AssocExt "aiff"
  !insertmacro AssocExt "aifc"
  !insertmacro AssocExt "ogg"
  !insertmacro AssocExt "oga"
  !insertmacro AssocExt "opus"
  !insertmacro AssocExt "spx"
  !insertmacro AssocExt "wma"
  !insertmacro AssocExt "ape"
  !insertmacro AssocExt "wv"
  !insertmacro AssocExt "tta"
  !insertmacro AssocExt "tak"
  !insertmacro AssocExt "mpc"
  !insertmacro AssocExt "dsf"
  !insertmacro AssocExt "dff"
  !insertmacro AssocExt "mka"
  !insertmacro AssocExt "caf"
  !insertmacro AssocExt "ac3"
  !insertmacro AssocExt "eac3"
  !insertmacro AssocExt "dts"
  !insertmacro AssocExt "amr"
  !insertmacro AssocExt "au"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd

Section "Uninstall"
  nsExec::Exec '"$INSTDIR\${EXE}" --quit'
  Sleep 2500
  nsExec::Exec 'taskkill /F /IM ${EXE}'
  ReadRegStr $DataDir HKCU "${REG}" "DataDir"
  ${If} $DataDir != ""
    !insertmacro DeleteData "$DataDir"
  ${EndIf}
  !insertmacro DeleteData "$INSTDIR\Data"
  !insertmacro DeleteData "$INSTDIR\Datos"
  !insertmacro DeleteData "$APPDATA\FudaAstra"
  Delete "$SMPROGRAMS\FudaAstra.lnk"
  Delete "$INSTDIR\${EXE}"
  Delete "$INSTDIR\LEEME.txt"
  Delete "$INSTDIR\README.txt"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\THIRD-PARTY-LICENSES.txt"
  Delete "$INSTDIR\datos.txt"
  Delete "$INSTDIR\data.txt"
  RMDir /r "$INSTDIR\mpv"
  Delete "$INSTDIR\Uninstall FudaAstra.exe"
  Delete "$INSTDIR\Desinstalar FudaAstra.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINST}"
  DeleteRegKey HKCU "${REG}"
  !insertmacro UnassocExt "mp3"
  !insertmacro UnassocExt "mp2"
  !insertmacro UnassocExt "m4a"
  !insertmacro UnassocExt "m4b"
  !insertmacro UnassocExt "aac"
  !insertmacro UnassocExt "alac"
  !insertmacro UnassocExt "flac"
  !insertmacro UnassocExt "wav"
  !insertmacro UnassocExt "wave"
  !insertmacro UnassocExt "w64"
  !insertmacro UnassocExt "aif"
  !insertmacro UnassocExt "aiff"
  !insertmacro UnassocExt "aifc"
  !insertmacro UnassocExt "ogg"
  !insertmacro UnassocExt "oga"
  !insertmacro UnassocExt "opus"
  !insertmacro UnassocExt "spx"
  !insertmacro UnassocExt "wma"
  !insertmacro UnassocExt "ape"
  !insertmacro UnassocExt "wv"
  !insertmacro UnassocExt "tta"
  !insertmacro UnassocExt "tak"
  !insertmacro UnassocExt "mpc"
  !insertmacro UnassocExt "dsf"
  !insertmacro UnassocExt "dff"
  !insertmacro UnassocExt "mka"
  !insertmacro UnassocExt "caf"
  !insertmacro UnassocExt "ac3"
  !insertmacro UnassocExt "eac3"
  !insertmacro UnassocExt "dts"
  !insertmacro UnassocExt "amr"
  !insertmacro UnassocExt "au"
  DeleteRegKey HKCU "Software\Classes\${PROGID}"
  DeleteRegKey HKCU "Software\Classes\Applications\${EXE}"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
