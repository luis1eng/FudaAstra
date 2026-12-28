# FudaAstra

English · [Español](#español) · [Português](#português) · [Français](#français) · [Deutsch](#deutsch) · [Italiano](#italiano) · [Русский](#русский) · [Bahasa Indonesia](#bahasa-indonesia) · [中文](#中文) · [日本語](#日本語)

A music player for the music on your computer, for Windows and Linux.

- **Windows:** run `FudaAstra-<version>-setup.exe` from [Releases](../../releases), or unzip the portable `.zip` and open `FudaAstra.exe`.
- **Linux:** install the `.deb`, or extract the `.tar.gz` and run `./fudaastra`. It needs `mpv`.
- The first time, add the folder where you keep your music.
- The only internet connection is to lrclib.net, to look up lyrics. You can turn it off in Settings.

## Español

Un reproductor para la música de tu computador, para Windows y Linux.

- **Windows:** ejecuta `FudaAstra-<versión>-setup.exe` de [Releases](../../releases), o descomprime el `.zip` portable y abre `FudaAstra.exe`.
- **Linux:** instala el `.deb`, o descomprime el `.tar.gz` y ejecuta `./fudaastra`. Necesita `mpv`.
- La primera vez, agrega la carpeta donde guardas tu música.
- La única conexión a internet es a lrclib.net, para buscar letras. Puedes apagarla en Ajustes.

## Português

Um player para as músicas do seu computador, para Windows e Linux.

- **Windows:** execute `FudaAstra-<versão>-setup.exe` em [Releases](../../releases), ou descompacte o `.zip` portátil e abra `FudaAstra.exe`.
- **Linux:** instale o `.deb`, ou extraia o `.tar.gz` e execute `./fudaastra`. Precisa do `mpv`.
- Na primeira vez, adicione a pasta onde você guarda suas músicas.
- A única conexão com a internet é com lrclib.net, para buscar letras. Você pode desligá-la nas Configurações.

## Français

Un lecteur pour la musique de votre ordinateur, pour Windows et Linux.

- **Windows :** lancez `FudaAstra-<version>-setup.exe` depuis [Releases](../../releases), ou décompressez le `.zip` portable et ouvrez `FudaAstra.exe`.
- **Linux :** installez le `.deb`, ou extrayez le `.tar.gz` et lancez `./fudaastra`. Il faut `mpv`.
- La première fois, ajoutez le dossier où vous gardez votre musique.
- La seule connexion à internet est vers lrclib.net, pour chercher les paroles. Vous pouvez la couper dans les Paramètres.

## Deutsch

Ein Player für die Musik auf deinem Computer, für Windows und Linux.

- **Windows:** Starte `FudaAstra-<Version>-setup.exe` aus den [Releases](../../releases), oder entpacke das portable `.zip` und öffne `FudaAstra.exe`.
- **Linux:** Installiere das `.deb`, oder entpacke das `.tar.gz` und starte `./fudaastra`. Benötigt `mpv`.
- Füge beim ersten Start den Ordner mit deiner Musik hinzu.
- Die einzige Internetverbindung geht zu lrclib.net, um Songtexte zu finden. Du kannst sie in den Einstellungen abschalten.

## Italiano

Un lettore per la musica del tuo computer, per Windows e Linux.

- **Windows:** avvia `FudaAstra-<versione>-setup.exe` da [Releases](../../releases), oppure estrai lo `.zip` portatile e apri `FudaAstra.exe`.
- **Linux:** installa il `.deb`, oppure estrai il `.tar.gz` e avvia `./fudaastra`. Serve `mpv`.
- La prima volta, aggiungi la cartella dove tieni la tua musica.
- L'unica connessione a internet è verso lrclib.net, per cercare i testi. Puoi disattivarla nelle Impostazioni.

## Русский

Плеер для музыки на вашем компьютере, для Windows и Linux.

- **Windows:** запустите `FudaAstra-<версия>-setup.exe` из [Releases](../../releases) или распакуйте переносной `.zip` и откройте `FudaAstra.exe`.
- **Linux:** установите `.deb` или распакуйте `.tar.gz` и запустите `./fudaastra`. Нужен `mpv`.
- При первом запуске добавьте папку, где хранится ваша музыка.
- Единственное подключение к интернету — к lrclib.net, для поиска текстов песен. Его можно отключить в Настройках.

## Bahasa Indonesia

Pemutar untuk musik di komputermu, untuk Windows dan Linux.

- **Windows:** jalankan `FudaAstra-<versi>-setup.exe` dari [Releases](../../releases), atau ekstrak `.zip` portabel lalu buka `FudaAstra.exe`.
- **Linux:** pasang `.deb`, atau ekstrak `.tar.gz` lalu jalankan `./fudaastra`. Butuh `mpv`.
- Saat pertama kali, tambahkan folder tempat kamu menyimpan musik.
- Satu-satunya koneksi internet adalah ke lrclib.net, untuk mencari lirik. Kamu bisa mematikannya di Pengaturan.

## 中文

播放电脑里音乐的播放器，适用于 Windows 和 Linux。

- **Windows：** 运行 [Releases](../../releases) 中的 `FudaAstra-<版本>-setup.exe`，或解压便携版 `.zip` 后打开 `FudaAstra.exe`。
- **Linux：** 安装 `.deb`，或解压 `.tar.gz` 后运行 `./fudaastra`。需要 `mpv`。
- 第一次使用时，添加存放音乐的文件夹。
- 唯一的网络连接是访问 lrclib.net 查找歌词，可以在设置中关闭。

## 日本語

パソコンの音楽を再生するプレーヤーです。Windows と Linux に対応しています。

- **Windows：** [Releases](../../releases) の `FudaAstra-<バージョン>-setup.exe` を実行するか、ポータブル版の `.zip` を展開して `FudaAstra.exe` を開きます。
- **Linux：** `.deb` をインストールするか、`.tar.gz` を展開して `./fudaastra` を実行します。`mpv` が必要です。
- 初回は、音楽を保存しているフォルダーを追加してください。
- インターネットへの接続は、歌詞を探すための lrclib.net だけです。設定でオフにできます。

## Build

Windows: `node scripts/get-mpv.mjs` (downloads a pinned mpv and checks its SHA-256), then `cargo build --release`.
Linux: `sudo apt install pkg-config libdbus-1-dev libxkbcommon-dev mpv`, then `cargo build --release` and `scripts/package-linux.sh`.
Tests: `node scripts/fixtures.mjs /tmp/fix && MELO_FIXTURES=/tmp/fix cargo test`.

## License

FudaAstra, by [luis1eng](https://github.com/luis1eng). Copyright (C) 2026 luis1eng, licensed under the GNU GPL v3: see [LICENSE](LICENSE). The Windows builds include mpv, also GPL: see `mpv/LICENSE-mpv.txt`.
