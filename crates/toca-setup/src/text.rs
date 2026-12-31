//! What the installer says, in the player's language.

use disc_image::Error;

use crate::install::Failure;

pub use toca_window::lang::{LANGUAGES, Lang};

pub fn words(lang: Lang) -> &'static Words {
    lang.pick(&PORTUGUESE, &ENGLISH)
}

/// The window's words; a text both languages have to have.
pub struct Words {
    pub installer: &'static str,
    /// The folder the game's own goes in by default, on the system's disk.
    pub games: &'static str,
    pub steps: [&'static str; 4],
    pub back: &'static str,
    pub next: &'static str,
    pub without_music: &'static str,
    pub other: &'static str,
    pub cancel: &'static str,
    pub choose: &'static str,
    pub install: &'static str,
    pub close: &'static str,

    pub disc: &'static str,
    pub disc_note: &'static str,
    pub no_file: &'static str,
    pub reading: &'static str,
    pub found: &'static str,
    pub no_music: &'static str,
    pub only_read: &'static str,
    /// The file dialog: its title, and its two kinds of file.
    pub pick_disc: &'static str,
    pub disc_images: &'static str,
    pub all_files: &'static str,

    pub folder: &'static str,
    pub folder_note: &'static str,
    pub pick_folder: &'static str,
    pub needed: &'static str,
    pub free: &'static str,
    pub shortcut: &'static str,

    pub installing: &'static str,
    pub installing_note: &'static str,
    pub copying: &'static str,
    pub music: &'static str,
    pub checking: &'static str,
    pub films: &'static str,
    pub stopping: &'static str,
    /// One for each `Step`, in order, and the shortcuts.
    pub tasks: [&'static str; 5],

    pub done: &'static str,
    pub done_note: &'static str,
    pub pad: &'static str,
    pub how_to_remove: &'static str,
    pub play: &'static str,
    pub no_films: &'static str,
    pub no_shortcut: &'static str,
    pub not_listed: &'static str,
    pub wont_start: &'static str,

    pub update: &'static str,
    pub update_title: &'static str,
    pub update_note: &'static str,
    pub update_keeps: &'static str,
    pub update_close: &'static str,
    pub install_new: &'static str,
    pub updating: &'static str,
    pub updated: &'static str,
    pub updated_note: &'static str,

    pub uninstaller: &'static str,
    pub remove: &'static str,
    pub remove_note: &'static str,
    pub keep: &'static str,
    pub keep_note: &'static str,
    pub disc_stays: &'static str,
    pub uninstall: &'static str,
    pub removing: &'static str,
    pub removed: &'static str,
    pub removed_kept: &'static str,
    pub removed_all: &'static str,
    pub others_left: &'static str,

    pub unknown: &'static str,
    pub unknown_note: &'static str,
    pub unknown_help: &'static str,
    pub copy_details: &'static str,
    pub copied: &'static str,
    pub unusable: &'static str,
    pub other_file: &'static str,
}

const PORTUGUESE: Words = Words {
    installer: "Instalador",
    games: "Jogos",
    steps: ["Disco", "Pasta", "Instalação", "Pronto"],
    back: "Voltar",
    next: "Continuar",
    without_music: "Continuar sem música",
    other: "Escolher outro",
    cancel: "Cancelar",
    choose: "Escolher...",
    install: "Instalar",
    close: "Fechar",

    disc: "Onde está o seu jogo?",
    disc_note: "Escolha a imagem do seu disco original: um arquivo CUE, BIN ou ISO.",
    no_file: "Nenhum arquivo escolhido",
    reading: "Lendo o disco...",
    found: "Jogo encontrado",
    no_music: "Este arquivo não tem as músicas do jogo. Se você tiver o CUE e o BIN, escolha o CUE. Também dá para instalar assim, sem música.",
    only_read: "O seu arquivo só é lido, nunca alterado.",
    pick_disc: "Escolha a imagem do seu disco",
    disc_images: "Imagens de disco (CUE, BIN, ISO)",
    all_files: "Todos os arquivos",

    folder: "Onde instalar?",
    folder_note: "Se não souber, deixe como está.",
    pick_folder: "Escolha onde instalar o jogo",
    needed: "Espaço necessário: cerca de",
    free: "Livre neste disco:",
    shortcut: "Criar atalho na área de trabalho",

    installing: "Instalando...",
    installing_note: "Isso costuma levar cerca de um minuto.",
    copying: "Copiando os arquivos do jogo",
    music: "Copiando as músicas do CD",
    checking: "Conferindo os arquivos copiados",
    films: "Preparando os vídeos de abertura",
    stopping: "Cancelando...",
    tasks: [
        "Copiar o jogo",
        "Copiar as músicas do CD",
        "Conferir os arquivos copiados",
        "Preparar os vídeos de abertura",
        "Criar os atalhos",
    ],

    done: "Tudo pronto!",
    done_note: "O jogo foi instalado e conferido. Você não precisa mais do disco para jogar.",
    pad: "Ligue o controle antes de abrir o jogo. Xbox e DualSense funcionam sem configurar nada.",
    how_to_remove: "Para remover o jogo, use Aplicativos nas configurações do Windows.",
    play: "Jogar agora",
    no_films: "Os vídeos de abertura não puderam ser preparados. O jogo funciona sem eles.",
    no_shortcut: "Um dos atalhos não pôde ser criado. Se precisar, abra o jogo pelo \"Jogar TOCA\", na pasta acima.",
    not_listed: "O jogo não pôde ser incluído na lista de Aplicativos do Windows. Para remover, abra o TOCASetup.exe da pasta acima com a opção --uninstall.",
    wont_start: "Não foi possível abrir o jogo. Tente pelo atalho, ou pelo \"Jogar TOCA\" na pasta acima.",

    update: "Atualizar",
    update_title: "O TOCA já está instalado",
    update_note: "Atualize para a versão deste instalador. Não precisa do disco.",
    update_keeps: "Seus recordes, campeonatos e configurações continuam como estão.",
    update_close: "Feche o jogo e o launcher antes de atualizar.",
    install_new: "Instalar em outra pasta",
    updating: "Atualizando...",
    updated: "Tudo atualizado!",
    updated_note: "Seus recordes, campeonatos e configurações continuam como estavam.",

    uninstaller: "Desinstalar",
    remove: "Desinstalar o TOCA?",
    remove_note: "O jogo e os atalhos serão removidos deste computador.",
    keep: "Manter meus recordes e configurações",
    keep_note: "Se instalar de novo, você continua de onde parou, com os campeonatos, os carros e as pistas que já liberou.",
    disc_stays: "A imagem do seu disco não será apagada.",
    uninstall: "Desinstalar",
    removing: "Removendo...",
    removed: "Jogo removido",
    removed_kept: "Seus recordes, campeonatos e configurações foram mantidos.",
    removed_all: "Os recordes, os campeonatos e as configurações também foram removidos.",
    others_left: "Alguns arquivos que não são do jogo ficaram nesta pasta:",

    unknown: "Não reconhecemos este disco",
    unknown_note: "O arquivo pode ser de outra edição do jogo. Nada foi instalado.",
    unknown_help: "O que fazer: escolha outro arquivo. Se o disco for original, copie os detalhes e guarde: eles permitem incluir a sua edição em uma próxima versão.",
    copy_details: "Copiar detalhes",
    copied: "Detalhes copiados.",
    unusable: "Não foi possível usar este arquivo",
    other_file: "Escolher outro arquivo",
};

const ENGLISH: Words = Words {
    installer: "Installer",
    games: "Games",
    steps: ["Disc", "Folder", "Installing", "Done"],
    back: "Back",
    next: "Continue",
    without_music: "Continue without music",
    other: "Choose another",
    cancel: "Cancel",
    choose: "Choose...",
    install: "Install",
    close: "Close",

    disc: "Where is your game?",
    disc_note: "Choose the image of your original disc: a CUE, BIN or ISO file.",
    no_file: "No file chosen",
    reading: "Reading the disc...",
    found: "Game found",
    no_music: "This file doesn't have the game's music. If you have the CUE and the BIN, choose the CUE. You can also install it like this, without music.",
    only_read: "Your file is only read, never changed.",
    pick_disc: "Choose the image of your disc",
    disc_images: "Disc images (CUE, BIN, ISO)",
    all_files: "All files",

    folder: "Where should it go?",
    folder_note: "If you are not sure, leave it as it is.",
    pick_folder: "Choose where to install the game",
    needed: "Space needed: about",
    free: "Free on this disk:",
    shortcut: "Create a desktop shortcut",

    installing: "Installing...",
    installing_note: "This usually takes about a minute.",
    copying: "Copying the game files",
    music: "Copying the CD music",
    checking: "Checking the copied files",
    films: "Preparing the opening videos",
    stopping: "Cancelling...",
    tasks: [
        "Copy the game",
        "Copy the CD music",
        "Check the copied files",
        "Prepare the opening videos",
        "Create the shortcuts",
    ],

    done: "All done!",
    done_note: "The game is installed and checked. You no longer need the disc to play.",
    pad: "Connect your controller before opening the game. Xbox and DualSense controllers work with no setup.",
    how_to_remove: "To remove the game, use Apps in Windows settings.",
    play: "Play now",
    no_films: "The opening videos couldn't be prepared. The game works without them.",
    no_shortcut: "One of the shortcuts couldn't be created. If you need to, open the game with \"Jogar TOCA\" in the folder above.",
    not_listed: "The game couldn't be added to Windows' list of apps. To remove it, start TOCASetup.exe in the folder above with the option --uninstall.",
    wont_start: "The game couldn't be opened. Try its shortcut, or \"Jogar TOCA\" in the folder above.",

    update: "Update",
    update_title: "TOCA is already installed",
    update_note: "Update it to this installer's version. The disc isn't needed.",
    update_keeps: "Your records, championships and settings stay as they are.",
    update_close: "Close the game and its launcher before updating.",
    install_new: "Install in another folder",
    updating: "Updating...",
    updated: "Up to date!",
    updated_note: "Your records, championships and settings are as they were.",

    uninstaller: "Uninstall",
    remove: "Uninstall TOCA?",
    remove_note: "The game and its shortcuts will be removed from this computer.",
    keep: "Keep my records and settings",
    keep_note: "If you install again, you carry on where you left off, with your championships and the cars and tracks you unlocked.",
    disc_stays: "Your disc image will not be deleted.",
    uninstall: "Uninstall",
    removing: "Removing...",
    removed: "Game removed",
    removed_kept: "Your records, championships and settings were kept.",
    removed_all: "The records, championships and settings were removed too.",
    others_left: "Some files that aren't the game's stayed in this folder:",

    unknown: "We don't recognise this disc",
    unknown_note: "The file may be from another edition of the game. Nothing was installed.",
    unknown_help: "What to do: choose another file. If your disc is original, copy the details and keep them: they allow your edition to be added in a later version.",
    copy_details: "Copy details",
    copied: "Details copied.",
    unusable: "This file can't be used",
    other_file: "Choose another file",
};

/// A need rounded up to the next hundred megabytes, to be read at a glance.
pub fn about(bytes: u64) -> String {
    format!("{} MB", bytes.div_ceil(1 << 20).next_multiple_of(100))
}

/// Free space, never more than there is.
pub fn free_size(bytes: u64) -> String {
    match bytes >> 30 {
        0..10 => format!("{} MB", bytes >> 20),
        gigabytes => format!("{gigabytes} GB"),
    }
}

/// A size as Windows shows it.
pub fn megabytes(bytes: u64) -> String {
    format!("{} MB", bytes.div_ceil(1 << 20))
}

/// What tells an unknown edition from the others.
pub fn details(sha256: &str) -> String {
    format!("TOURCARS.EXE SHA-256: {sha256}")
}

/// What went wrong and what to do about it.
pub fn failure(lang: Lang, failure: &Failure) -> String {
    let t = |pt: &str, en: &str| lang.pick(pt, en).to_owned();
    match failure {
        Failure::Image(Error::Io(path, e)) => lang.pick(
            format!("Não foi possível ler o arquivo {}.\n({e})", path.display()),
            format!("The file {} can't be read.\n({e})", path.display()),
        ),
        Failure::Image(Error::NotADisc) => t(
            "Este arquivo não é a imagem de um disco de jogo. Escolha um arquivo CUE, BIN ou ISO.",
            "This file isn't the image of a game disc. Choose a CUE, BIN or ISO file.",
        ),
        Failure::Image(Error::MissingBin(name)) => lang.pick(
            format!("Falta o arquivo \"{name}\". Ele precisa estar na mesma pasta do arquivo CUE."),
            format!(
                "The file \"{name}\" is missing. It has to be in the same folder as the CUE file."
            ),
        ),
        Failure::Image(Error::MusicFormat(name)) => lang.pick(
            format!("As músicas deste disco estão em \"{name}\", um formato que o instalador não lê. Escolha uma imagem com as músicas em BIN."),
            format!("This disc's music is in \"{name}\", a format the installer can't read. Choose an image with the music in BIN."),
        ),
        Failure::Image(Error::BadCue) => t(
            "Este arquivo CUE não descreve um disco de jogo. Tente escolher o arquivo BIN.",
            "This CUE file doesn't describe a game disc. Try choosing the BIN file.",
        ),
        Failure::Image(Error::Truncated | Error::Damaged(_)) | Failure::DamagedImage => t(
            "A imagem do disco está incompleta ou danificada. Nada foi instalado. \
             Faça uma nova cópia do seu disco e tente de novo.",
            "The disc image is incomplete or damaged. Nothing was installed. \
             Make a new copy of your disc and try again.",
        ),
        Failure::NotTheGame => t(
            "Este disco não é o do TOCA Touring Car Championship. Escolha outro arquivo.",
            "This isn't the TOCA Touring Car Championship disc. Choose another file.",
        ),
        Failure::UnknownEdition(sha256) => lang.pick(
            format!("Este disco é de uma edição do jogo que o instalador ainda não conhece. Nada foi instalado.\n{}", details(sha256)),
            format!("This disc is an edition of the game the installer doesn't know yet. Nothing was installed.\n{}", details(sha256)),
        ),
        Failure::TargetInUse(path) => lang.pick(
            format!(
                "A pasta {} já tem arquivos. Escolha uma pasta nova ou vazia.",
                path.display()
            ),
            format!(
                "The folder {} already has files. Choose a new or empty one.",
                path.display()
            ),
        ),
        Failure::Installed => t(
            "O jogo já está instalado nesta pasta. Você pode atualizar, mantendo os recordes e as configurações, ou escolher outra pasta.",
            "The game is already installed in this folder. You can update it, keeping your records and settings, or choose another folder.",
        ),
        Failure::TooLong(_) => t(
            "O caminho desta pasta é longo demais para o jogo. Escolha uma pasta mais perto do início do disco, como a sugerida.",
            "This folder's path is too long for the game. Choose one closer to the start of the disk, like the suggested one.",
        ),
        Failure::NotInstalled(path) => lang.pick(
            format!("Não há um jogo instalado por este programa em {}.", path.display()),
            format!("There is no game installed by this program in {}.", path.display()),
        ),
        Failure::Running => t(
            "O jogo ou o launcher está aberto. Feche e tente de novo.",
            "The game or its launcher is open. Close it and try again.",
        ),
        Failure::Locked(path, e) => lang.pick(
            format!("Não foi possível apagar {}. Feche os programas que possam estar usando esse arquivo e tente de novo.\n({e})", path.display()),
            format!("{} can't be deleted. Close the programs that may be using it and try again.\n({e})", path.display()),
        ),
        Failure::NoSpace {
            needed,
            free: Some(free),
        } => {
            let (needed, free) = (megabytes(*needed), megabytes(*free));
            lang.pick(
                format!("Falta espaço: são necessários {needed}, e há {free} livres. Libere espaço ou escolha outro disco."),
                format!("Not enough space: {needed} are needed and {free} are free. Make room or choose another disk."),
            )
        }
        Failure::NoSpace { free: None, .. } => t(
            "O disco ficou sem espaço, e a cópia foi desfeita. Libere espaço ou escolha outro disco.",
            "The disk is full, and the copy was undone. Make room or choose another disk.",
        ),
        Failure::Write(path, e) => lang.pick(
            format!(
                "Não foi possível gravar em {}. Tente outra pasta.\n({e})",
                path.display()
            ),
            format!(
                "Can't write to {}. Try another folder.\n({e})",
                path.display()
            ),
        ),
        Failure::BadCopy(path) => lang.pick(
            format!(
                "O arquivo {} não foi gravado corretamente. Tente de novo ou escolha outro disco.",
                path.display()
            ),
            format!(
                "The file {} wasn't written correctly. Try again or choose another disk.",
                path.display()
            ),
        ),
        Failure::Cancelled => t(
            "Instalação cancelada. Nada ficou instalado.",
            "Installation cancelled. Nothing was left installed.",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_easy_to_read() {
        assert_eq!(about(726 << 20), "800 MB");
        assert_eq!(free_size((3 << 30) - 1), "3071 MB");
        assert_eq!(free_size((268 << 30) + 5), "268 GB");
    }
}
