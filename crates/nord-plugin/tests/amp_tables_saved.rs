//! The plugin reads the Amp drive tables of the saved update file before it builds an engine
//! (D1371). A test binary of its own: the tables are process global and the first file stays, and
//! the environment variables set here would race with other tests.

use nord_core::user_config;

#[test]
fn the_saved_update_file_installs_the_amp_tables() {
    let Some(file) = std::env::var("NS4_OS_UPDATE_166").ok() else {
        nord_testskip::skip("NS4_OS_UPDATE_166 unset: needs the OS v1.66 update file");
        return;
    };
    let file = std::fs::canonicalize(&file).expect("NS4_OS_UPDATE_166 names no file");
    let home = std::env::temp_dir().join(format!("nd-amp-saved-{}", std::process::id()));
    for var in ["HOME", "XDG_CONFIG_HOME", "APPDATA"] {
        std::env::set_var(var, &home);
    }
    std::env::remove_var("NS4_WAVE_TABLES");
    let config = user_config::default_config_path().expect("a config path");
    assert!(config.starts_with(&home), "{}", config.display());
    user_config::update(&config, |c| {
        c.os_update_path = Some(file.to_str().expect("a UTF-8 path").to_string());
    })
    .unwrap();
    assert!(!nord_core::fx::amp_drive_firmware_loaded());

    nord_plugin::wave_tables::install_saved_engine_tables();

    let loaded = nord_core::fx::amp_drive_firmware_loaded();
    let _ = std::fs::remove_dir_all(&home);
    assert!(loaded);
}
