use std::fs;
use std::os::unix::fs::symlink;

use super::{SaveSourceKind, linux_install_dirs, linux_save_roots};
use crate::steam_linux::SteamPaths;

#[test]
fn discovers_steam_and_proton_paths_from_a_secondary_library() {
    let home = tempfile::tempdir().unwrap();
    let steam_root = home
        .path()
        .join(".var/app/com.valvesoftware.Steam/.local/share/Steam");
    let library = home.path().join("Secondary Library");
    fs::create_dir_all(steam_root.join("steamapps")).unwrap();
    fs::create_dir_all(library.join("steamapps")).unwrap();
    fs::create_dir_all(home.path().join(".steam")).unwrap();
    symlink(&steam_root, home.path().join(".steam/steam")).unwrap();
    fs::write(
        steam_root.join("steamapps/libraryfolders.vdf"),
        format!(
            "\"libraryfolders\"\n{{\n  \"1\"\n  {{\n    \"path\" \"{}\"\n  }}\n}}\n",
            library.display()
        ),
    )
    .unwrap();
    fs::write(
        library.join("steamapps/appmanifest_219990.acf"),
        "\"AppState\"\n{\n  \"installdir\" \"Custom Grim Dawn\"\n}\n",
    )
    .unwrap();

    let install = library.join("steamapps/common/Custom Grim Dawn");
    fs::create_dir_all(install.join("database")).unwrap();
    fs::write(install.join("database/database.arz"), []).unwrap();
    let local = library.join(
        "steamapps/compatdata/219990/pfx/drive_c/users/steamuser/My Documents/My Games/Grim Dawn/save/main",
    );
    let cloud = steam_root.join("userdata/123/219990/remote/save/main");
    for save in [&local, &cloud] {
        fs::create_dir_all(save.join("_Fixture")).unwrap();
        fs::write(save.join("_Fixture/player.gdc"), []).unwrap();
    }

    let steam = SteamPaths::from_locations(Some(home.path()), None);
    assert_eq!(linux_install_dirs(&steam), vec![install]);
    let roots = linux_save_roots(&steam);
    assert_eq!(roots.len(), 2);
    assert_eq!(roots[0].path, local);
    assert_eq!(roots[0].kind, SaveSourceKind::LocalDocuments);
    assert_eq!(roots[0].character_count, 1);
    assert_eq!(roots[1].path, cloud);
    assert_eq!(roots[1].kind, SaveSourceKind::SteamCloud);
}
