//! Settings of FreeKerf, stored as TOML (`settings.toml`).
//!
//! The file has a `version`; older versions are migrated when loaded and newer
//! ones are refused (written by a newer FreeKerf). The JSON schema of the file is
//! generated from this model ([`json_schema`]) and checked in CI. Reading and writing
//! the file goes through [`SettingsStore`], so this crate does no I/O.

use std::collections::BTreeMap;

use freekerf_protocol::host::{DEFAULT_FOOTER, DEFAULT_HEADER, DEFAULT_PASSES};
use freekerf_protocol::{AutoCooling, FirmwareKind, HostOptions, StreamingMode};
pub use freekerf_session::{CallerKind, Tier};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Current version of the settings file.
pub const VERSION: u32 = 2;

/// Errors.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    /// Not valid TOML or not matching the model.
    #[error("invalid settings: {0}")]
    Invalid(String),
    /// Written by a newer FreeKerf.
    #[error("settings version {found} is newer than this FreeKerf supports ({supported})")]
    TooNew {
        /// Version in the file.
        found: u32,
        /// Newest supported.
        supported: u32,
    },
    /// Unknown key.
    #[error("unknown setting `{0}`")]
    UnknownKey(String),
    /// A key only the user may change in the app (automation, permissions).
    #[error("`{0}` can only be changed by the user")]
    UserOnly(String),
    /// Storage failure.
    #[error("storage: {0}")]
    Storage(String),
}

/// Where settings are kept (a file in the app; memory in tests).
pub trait SettingsStore: Send + Sync {
    /// The stored text, `None` when nothing was saved yet.
    ///
    /// # Errors
    /// On storage failures.
    fn load(&self) -> Result<Option<String>, SettingsError>;

    /// Replaces the stored text.
    ///
    /// # Errors
    /// On storage failures.
    fn save(&self, text: &str) -> Result<(), SettingsError>;
}

/// In-memory store (tests, `--no-settings`).
#[derive(Debug, Default)]
pub struct MemoryStore(std::sync::Mutex<Option<String>>);

impl SettingsStore for MemoryStore {
    fn load(&self) -> Result<Option<String>, SettingsError> {
        Ok(self
            .0
            .lock()
            .map_err(|e| SettingsError::Storage(e.to_string()))?
            .clone())
    }

    fn save(&self, text: &str) -> Result<(), SettingsError> {
        *self.0.lock().map_err(|e| SettingsError::Storage(e.to_string()))? = Some(text.to_owned());
        Ok(())
    }
}

/// Firmware family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum Firmware {
    /// Grbl, grblHAL and compatible.
    Grbl,
    /// Smoothieware.
    Smoothie,
    /// Marlin.
    Marlin,
    /// VigoWork.
    VigoWork,
}

impl From<Firmware> for FirmwareKind {
    fn from(f: Firmware) -> Self {
        match f {
            Firmware::Grbl => Self::Grbl,
            Firmware::Smoothie => Self::Smoothie,
            Firmware::Marlin => Self::Marlin,
            Firmware::VigoWork => Self::VigoWork,
        }
    }
}

/// Streaming mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum Streaming {
    /// Fill the RX buffer (character counting).
    Buffered,
    /// One line at a time.
    Synchronous,
    /// One line at a time, failed job lines retried 3 times.
    RepeatOnError,
}

impl From<Streaming> for StreamingMode {
    fn from(s: Streaming) -> Self {
        match s {
            Streaming::Buffered => Self::Buffered,
            Streaming::Synchronous => Self::Synchronous,
            Streaming::RepeatOnError => Self::RepeatOnError,
        }
    }
}

/// How to reach the machine and how to talk to it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct MachineSettings {
    /// Firmware family.
    pub firmware: Firmware,
    /// Last serial port used.
    pub port: Option<String>,
    /// Baud rate.
    pub baud: u32,
    /// Streaming mode.
    pub streaming_mode: Streaming,
    /// Soft reset when connecting.
    pub reset_on_connect: bool,
    /// Ask `$I` when connecting.
    pub query_machine_info: bool,
    /// Status query period, ms.
    pub status_query_ms: u64,
    /// Hardware PWM: `S0` does not burn.
    pub support_pwm: bool,
    /// Continuous jog (jog while pressed).
    pub continuous_jog: bool,
    /// Count a garbled line that contains `ok` as an `ok` (tolerates a noisy link).
    pub accept_broken_ok: bool,
    /// Automatic cooling cycles.
    pub auto_cooling: AutoCoolingSettings,
}

impl Default for MachineSettings {
    fn default() -> Self {
        Self {
            firmware: Firmware::Grbl,
            port: None,
            baud: 115_200,
            streaming_mode: Streaming::Buffered,
            reset_on_connect: true,
            query_machine_info: true,
            status_query_ms: 500,
            support_pwm: true,
            continuous_jog: false,
            accept_broken_ok: true,
            auto_cooling: AutoCoolingSettings::default(),
        }
    }
}

/// Automatic cooling: hold the job `off_s` every `on_s` seconds of work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct AutoCoolingSettings {
    /// Enabled.
    pub enabled: bool,
    /// Work time, seconds.
    pub on_s: u64,
    /// Pause, seconds.
    pub off_s: u64,
}

impl Default for AutoCoolingSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            on_s: 600,
            off_s: 60,
        }
    }
}

/// Code around jobs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct JobSettings {
    /// Before the program (`[expr]` allowed; `!`, `~`, `?`, `ctrl-x`, `0xNN` are sent at once).
    pub header: String,
    /// Between passes.
    pub passes: String,
    /// After the program.
    pub footer: String,
}

impl Default for JobSettings {
    fn default() -> Self {
        Self {
            header: DEFAULT_HEADER.into(),
            passes: DEFAULT_PASSES.into(),
            footer: DEFAULT_FOOTER.into(),
        }
    }
}

/// Jog defaults.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct JogSettings {
    /// Step, mm.
    pub step_mm: f64,
    /// Feed, mm/min.
    pub speed_mm_min: f64,
}

impl Default for JogSettings {
    fn default() -> Self {
        Self {
            step_mm: 1.0,
            speed_mm_min: 1000.0,
        }
    }
}

/// MCP server settings (§9 of the plan). Changed only by the user, never by
/// actions, scripts or agents.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct McpSettings {
    /// MCP server enabled (off by default).
    pub enabled: bool,
    /// Agents may use `machine` actions. Agents never get `laser` actions.
    pub allow_machine: bool,
}

/// A permission granted by the user with the scope "always" (PLAN §9.5): `caller`
/// named `name` may use actions up to `tier` without asking.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Grant {
    /// Kind of caller (`macro`, `agent`).
    pub caller: CallerKind,
    /// Caller name (macro name, MCP client name).
    pub name: String,
    /// Macros: hash of the code; editing the macro invalidates the grant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code_hash: Option<String>,
    /// Highest tier granted.
    pub tier: Tier,
}

/// Automation (scripts and agents).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct AutomationSettings {
    /// MCP.
    pub mcp: McpSettings,
    /// Permissions granted "always" (revoked by removing them).
    pub grants: Vec<Grant>,
}

/// Colour theme of the app.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// Dark (default: workshops with little light).
    #[default]
    Dark,
    /// Light.
    Light,
}

/// Size of controls.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Density {
    /// From the last input used: touch → comfortable, mouse or pen → compact.
    #[default]
    Auto,
    /// Mouse and pen.
    Compact,
    /// Touch (44 px targets).
    Comfortable,
}

/// Length units shown in the app (the machine always works in mm).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Units {
    /// Millimetres.
    #[default]
    Mm,
    /// Inches.
    In,
}

/// Appearance of the desktop app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct UiSettings {
    /// Language: `auto` (the system's) or a locale of `ui/i18n` (`en`, `pt-BR`, `de`...).
    pub language: String,
    /// Theme.
    pub theme: Theme,
    /// High contrast (on top of the theme).
    pub high_contrast: bool,
    /// Density of the controls.
    pub density: Density,
    /// Units shown.
    pub units: Units,
    /// The welcome was shown and closed (it opens by itself on the first run only).
    pub welcomed: bool,
    /// Width of the dock in the wide layout, in pixels; `0` is the default width.
    /// The app keeps it between a minimum and half the window.
    pub dock_width_px: u32,
    /// Height of the layers panel in the wide Design dock, in percent of the dock;
    /// `0` is the default height. The app keeps it between 15 and 85.
    pub dock_layers_pct: u8,
    /// Show the built-in machine emulator in the UI (developer option, hidden by default).
    pub show_emulator: bool,
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            language: "auto".into(),
            theme: Theme::default(),
            high_contrast: false,
            density: Density::default(),
            units: Units::default(),
            welcomed: false,
            dock_width_px: 0,
            dock_layers_pct: 0,
            show_emulator: false,
        }
    }
}

/// A custom button of the machine panel: G-code (custom code with `[expr]`) run on
/// a click. Running it can turn the laser on, so it goes through the fire
/// confirmation (`machine.custom_code`, tier `laser`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct CustomButton {
    /// Label.
    pub label: String,
    /// Custom code (`[expr]` allowed; `!`, `~`, `?`, `ctrl-x`, `0xNN` sent at once).
    pub code: String,
    /// Icon name of the design system (`target`, `air`...), optional.
    pub icon: Option<String>,
}

/// Safety settings: user-only, like automation (actions, scripts and agents cannot
/// change them).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct SafetySettings {
    /// Seconds before "Fire laser" can be pressed (1-10, default 3).
    pub fire_countdown_s: u64,
}

impl Default for SafetySettings {
    fn default() -> Self {
        Self { fire_countdown_s: 3 }
    }
}

/// The whole settings file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    /// Format version.
    pub version: u32,
    /// Machine connection.
    pub machine: MachineSettings,
    /// Job custom code.
    pub job: JobSettings,
    /// Jog.
    pub jog: JogSettings,
    /// Automation (user-only).
    pub automation: AutomationSettings,
    /// Appearance of the desktop app (added in M4a; files without it get the defaults).
    pub ui: UiSettings,
    /// Custom buttons of the machine panel (added in M4a; none by default).
    pub buttons: Vec<CustomButton>,
    /// Safety (user-only; added in M4a).
    pub safety: SafetySettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: VERSION,
            machine: MachineSettings::default(),
            job: JobSettings::default(),
            jog: JogSettings::default(),
            automation: AutomationSettings::default(),
            ui: UiSettings::default(),
            buttons: Vec::new(),
            safety: SafetySettings::default(),
        }
    }
}

impl Settings {
    /// Parses a settings file, migrating older versions.
    ///
    /// # Errors
    /// Invalid TOML, unknown keys, or a version newer than [`VERSION`].
    pub fn from_toml(text: &str) -> Result<Self, SettingsError> {
        let mut value: toml::Table = text
            .parse()
            .map_err(|e: toml::de::Error| SettingsError::Invalid(e.to_string()))?;
        let found = match value.get("version") {
            None => 0,
            Some(v) => v
                .as_integer()
                .and_then(|v| u32::try_from(v).ok())
                .ok_or_else(|| SettingsError::Invalid("`version` must be a positive integer".into()))?,
        };
        if found > VERSION {
            return Err(SettingsError::TooNew {
                found,
                supported: VERSION,
            });
        }
        migrate(&mut value, found);
        let s: Self = toml::Value::Table(value)
            .try_into()
            .map_err(|e: toml::de::Error| SettingsError::Invalid(e.to_string()))?;
        Ok(s)
    }

    /// The file contents.
    ///
    /// # Errors
    /// Never in practice (the model always serializes).
    pub fn to_toml(&self) -> Result<String, SettingsError> {
        toml::to_string_pretty(self).map_err(|e| SettingsError::Invalid(e.to_string()))
    }

    /// Loads from a store (defaults when nothing is stored).
    ///
    /// # Errors
    /// Invalid or too new file, storage errors.
    pub fn load(store: &dyn SettingsStore) -> Result<Self, SettingsError> {
        store
            .load()?
            .map_or_else(|| Ok(Self::default()), |t| Self::from_toml(&t))
    }

    /// Saves to a store.
    ///
    /// # Errors
    /// Storage errors.
    pub fn save(&self, store: &dyn SettingsStore) -> Result<(), SettingsError> {
        store.save(&self.to_toml()?)
    }

    /// The protocol options these settings give.
    #[must_use]
    pub fn host_options(&self) -> HostOptions {
        let m = &self.machine;
        HostOptions {
            streaming_mode: m.streaming_mode.into(),
            reset_on_connect: m.reset_on_connect,
            query_machine_info: m.query_machine_info,
            continuous_jog: m.continuous_jog,
            status_query_ms: m.status_query_ms.max(50),
            custom_header: self.job.header.clone(),
            custom_passes: self.job.passes.clone(),
            custom_footer: self.job.footer.clone(),
            support_pwm: m.support_pwm,
            auto_cooling: m.auto_cooling.enabled.then(|| AutoCooling {
                on_ms: m.auto_cooling.on_s * 1000,
                off_ms: m.auto_cooling.off_s * 1000,
            }),
            jog_step_mm: self.jog.step_mm,
            jog_speed_mm_min: self.jog.speed_mm_min,
            accept_broken_ok: m.accept_broken_ok,
            last_known_version: None,
            last_known_settings: None,
        }
    }

    /// Value of a dotted key (`machine.baud`) as JSON.
    ///
    /// # Errors
    /// Unknown key.
    pub fn get(&self, key: &str) -> Result<serde_json::Value, SettingsError> {
        let root = serde_json::to_value(self).map_err(|e| SettingsError::Invalid(e.to_string()))?;
        key.split('.')
            .try_fold(&root, |v, part| v.get(part))
            .cloned()
            .ok_or_else(|| SettingsError::UnknownKey(key.to_owned()))
    }

    /// Sets a dotted key from JSON. `automation.*` and `safety.*` are refused when `user` is false:
    /// only the user changes it, in the app or with `freekerf config set`.
    ///
    /// # Errors
    /// Unknown key, user-only key, or a value of the wrong type.
    pub fn set(&mut self, key: &str, value: serde_json::Value, user: bool) -> Result<(), SettingsError> {
        let user_only = ["automation", "safety"]
            .iter()
            .any(|k| key == *k || key.starts_with(&format!("{k}.")));
        if !user && (user_only || key == "version") {
            return Err(SettingsError::UserOnly(key.to_owned()));
        }
        let mut root = serde_json::to_value(&*self).map_err(|e| SettingsError::Invalid(e.to_string()))?;
        let mut slot = &mut root;
        for part in key.split('.') {
            slot = slot
                .get_mut(part)
                .ok_or_else(|| SettingsError::UnknownKey(key.to_owned()))?;
        }
        *slot = value;
        *self = serde_json::from_value(root).map_err(|e| SettingsError::Invalid(format!("{key}: {e}")))?;
        Ok(())
    }

    /// Dotted names of every leaf setting.
    #[must_use]
    pub fn keys(&self) -> Vec<String> {
        fn walk(prefix: &str, v: &serde_json::Value, out: &mut Vec<String>) {
            match v {
                serde_json::Value::Object(map) => {
                    for (k, v) in map {
                        let p = if prefix.is_empty() {
                            k.clone()
                        } else {
                            format!("{prefix}.{k}")
                        };
                        walk(&p, v, out);
                    }
                }
                _ => out.push(prefix.to_owned()),
            }
        }
        let mut out = Vec::new();
        if let Ok(v) = serde_json::to_value(self) {
            walk("", &v, &mut out);
        }
        out
    }
}

/// Upgrades the raw table from `from` to [`VERSION`].
fn migrate(table: &mut toml::Table, from: u32) {
    if from < 1 {
        // version 0 (unversioned drafts): `[machine] streaming = ...` was renamed
        if let Some(toml::Value::Table(m)) = table.get_mut("machine")
            && let Some(v) = m.remove("streaming")
        {
            m.insert("streaming_mode".into(), v);
        }
    }
    if from < 2 {
        // version 1: agents could be allowed `laser` actions; they never are now
        if let Some(toml::Value::Table(a)) = table.get_mut("automation")
            && let Some(toml::Value::Table(m)) = a.get_mut("mcp")
        {
            m.remove("allow_laser");
        }
    }
    table.insert("version".into(), toml::Value::Integer(i64::from(VERSION)));
}

/// JSON schema of the settings file (committed as `doc/schema/settings.schema.json`).
#[must_use]
pub fn json_schema() -> String {
    let schema = schemars::schema_for!(Settings);
    let mut s = serde_json::to_string_pretty(&schema).unwrap_or_default();
    s.push('\n');
    s
}

/// What the app remembers about the last machine (not user settings).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MachineCache {
    /// Last firmware version seen.
    pub version: Option<freekerf_protocol::FirmwareVersion>,
    /// Last `$$` table read.
    pub settings: Option<freekerf_protocol::GrblSettings>,
    /// Laser life counters.
    pub laser_life: Vec<freekerf_protocol::LaserLifeCounter>,
    /// Free-form values for later use.
    pub extra: BTreeMap<String, String>,
}

impl MachineCache {
    /// Parses the cache file, JSON (an unreadable cache is replaced by an empty one).
    #[must_use]
    pub fn from_json(text: &str) -> Self {
        serde_json::from_str(text).unwrap_or_default()
    }

    /// Serializes the cache as JSON (not meant to be edited by hand).
    #[must_use]
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_round_trip() {
        let s = Settings::default();
        let text = s.to_toml().unwrap();
        assert!(text.contains("version = 2"));
        assert_eq!(Settings::from_toml(&text).unwrap(), s);
        assert_eq!(Settings::from_toml("").unwrap().version, VERSION);
    }

    #[test]
    fn partial_files_use_defaults() {
        let s = Settings::from_toml("version = 1\n[machine]\nbaud = 250000\n").unwrap();
        assert_eq!(s.machine.baud, 250_000);
        assert!(s.machine.reset_on_connect);
        assert!(!s.automation.mcp.enabled);
        assert!(s.automation.grants.is_empty());
    }

    #[test]
    fn grants_round_trip() {
        let mut s = Settings::default();
        s.automation.grants = vec![
            Grant {
                caller: CallerKind::Agent,
                name: "claude".into(),
                code_hash: None,
                tier: Tier::Machine,
            },
            Grant {
                caller: CallerKind::Macro,
                name: "frame.js".into(),
                code_hash: Some("abc".into()),
                tier: Tier::Machine,
            },
        ];
        let text = s.to_toml().unwrap();
        assert!(text.contains("[[automation.grants]]"), "{text}");
        assert_eq!(Settings::from_toml(&text).unwrap(), s);
        let mut t = Settings::default();
        t.set("automation.grants", serde_json::json!([]), true).unwrap();
        assert!(t.set("automation.grants", serde_json::json!([]), false).is_err());
    }

    #[test]
    fn ui_section_is_optional_and_settable() {
        // files written before M4a have no [ui]: defaults, no migration needed
        let s = Settings::from_toml("version = 1\n[jog]\nstep_mm = 5.0\n").unwrap();
        assert_eq!(s.ui, UiSettings::default());
        assert_eq!(
            (s.ui.theme, s.ui.density, s.ui.units),
            (Theme::Dark, Density::Auto, Units::Mm)
        );
        let mut s = Settings::default();
        s.set("ui.theme", serde_json::json!("light"), false).unwrap();
        s.set("ui.high_contrast", serde_json::json!(true), false).unwrap();
        s.set("ui.density", serde_json::json!("comfortable"), false)
            .unwrap();
        s.set("ui.units", serde_json::json!("in"), false).unwrap();
        s.set("ui.language", serde_json::json!("pt-BR"), false).unwrap();
        // files without `welcomed` show the welcome once
        assert!(!s.ui.welcomed);
        s.set("ui.welcomed", serde_json::json!(true), false).unwrap();
        let back = Settings::from_toml(&s.to_toml().unwrap()).unwrap();
        assert!(back.ui.welcomed);
        // files without the dock sizes use the default sizes (0)
        assert_eq!((back.ui.dock_width_px, back.ui.dock_layers_pct), (0, 0));
        s.set("ui.dock_width_px", serde_json::json!(420), false).unwrap();
        s.set("ui.dock_layers_pct", serde_json::json!(60), false).unwrap();
        let back = Settings::from_toml(&s.to_toml().unwrap()).unwrap();
        assert_eq!((back.ui.dock_width_px, back.ui.dock_layers_pct), (420, 60));
        assert!(s.set("ui.dock_width_px", serde_json::json!(-1), false).is_err());
        assert_eq!(back.ui.theme, Theme::Light);
        assert!(back.ui.high_contrast);
        assert_eq!(back.ui.density, Density::Comfortable);
        assert_eq!(back.ui.units, Units::In);
        assert_eq!(back.ui.language, "pt-BR");
        assert_eq!(UiSettings::default().language, "auto");
        assert!(s.set("ui.theme", serde_json::json!("sepia"), false).is_err());
    }

    #[test]
    fn safety_is_user_only() {
        let mut s = Settings::default();
        assert_eq!(s.safety.fire_countdown_s, 3);
        assert!(matches!(
            s.set("safety.fire_countdown_s", serde_json::json!(0), false),
            Err(SettingsError::UserOnly(_))
        ));
        s.set("safety.fire_countdown_s", serde_json::json!(5), true)
            .unwrap();
        assert_eq!(s.safety.fire_countdown_s, 5);
    }

    #[test]
    fn custom_buttons() {
        let s = Settings::from_toml(
            "version = 1\n[[buttons]]\nlabel = \"Air\"\ncode = \"M8\"\nicon = \"air\"\n[[buttons]]\nlabel = \"Focus\"\ncode = \"M3 S10\"\n",
        )
        .unwrap();
        assert_eq!(s.buttons.len(), 2);
        assert_eq!(s.buttons[0].icon.as_deref(), Some("air"));
        assert_eq!(s.buttons[1].icon, None);
        assert_eq!(Settings::from_toml(&s.to_toml().unwrap()).unwrap(), s);
        let mut t = Settings::default();
        assert!(t.buttons.is_empty());
        t.set(
            "buttons",
            serde_json::json!([{"label": "Home", "code": "$H"}]),
            false,
        )
        .unwrap();
        assert_eq!(t.buttons[0].code, "$H");
    }

    #[test]
    fn migration_from_version_0() {
        let s = Settings::from_toml("[machine]\nstreaming = \"Synchronous\"\n").unwrap();
        assert_eq!(s.machine.streaming_mode, Streaming::Synchronous);
        assert_eq!(s.version, VERSION);
    }

    #[test]
    fn migration_from_version_1() {
        let s = Settings::from_toml(
            "version = 1\n[automation.mcp]\nenabled = true\nallow_machine = true\nallow_laser = true\n",
        )
        .unwrap();
        assert!(s.automation.mcp.enabled && s.automation.mcp.allow_machine);
        assert_eq!(s.version, VERSION);
        assert!(!s.to_toml().unwrap().contains("allow_laser"));
        // without an [automation] table
        assert_eq!(Settings::from_toml("version = 1").unwrap().version, VERSION);
    }

    #[test]
    fn errors() {
        assert!(matches!(
            Settings::from_toml("version = 99"),
            Err(SettingsError::TooNew { found: 99, .. })
        ));
        assert!(matches!(
            Settings::from_toml("version = -1"),
            Err(SettingsError::Invalid(_))
        ));
        assert!(matches!(
            Settings::from_toml("nope = 1"),
            Err(SettingsError::Invalid(_))
        ));
        assert!(matches!(
            Settings::from_toml("[machine"),
            Err(SettingsError::Invalid(_))
        ));
        let e = Settings::from_toml("version = 99").unwrap_err();
        assert!(e.to_string().contains("newer"));
    }

    #[test]
    fn get_and_set_dotted_keys() {
        let mut s = Settings::default();
        assert_eq!(s.get("machine.baud").unwrap(), serde_json::json!(115_200));
        s.set(
            "machine.streaming_mode",
            serde_json::json!("RepeatOnError"),
            false,
        )
        .unwrap();
        assert_eq!(s.machine.streaming_mode, Streaming::RepeatOnError);
        assert!(matches!(
            s.set("machine.nope", serde_json::json!(1), false),
            Err(SettingsError::UnknownKey(_))
        ));
        assert!(matches!(
            s.set("machine.baud", serde_json::json!("fast"), false),
            Err(SettingsError::Invalid(_))
        ));
        assert!(matches!(
            s.set("automation.mcp.enabled", serde_json::json!(true), false),
            Err(SettingsError::UserOnly(_))
        ));
        s.set("automation.mcp.enabled", serde_json::json!(true), true)
            .unwrap();
        assert!(s.automation.mcp.enabled);
        assert!(s.get("nope").is_err());
        assert!(s.keys().contains(&"machine.auto_cooling.on_s".to_owned()));
    }

    #[test]
    fn host_options_follow_the_settings() {
        let mut s = Settings::default();
        s.machine.auto_cooling.enabled = true;
        s.machine.status_query_ms = 1;
        s.machine.firmware = Firmware::Marlin;
        s.jog.step_mm = 2.5;
        s.jog.speed_mm_min = 1200.0;
        assert!(s.host_options().accept_broken_ok);
        s.machine.accept_broken_ok = false;
        let o = s.host_options();
        assert_eq!((o.jog_step_mm, o.jog_speed_mm_min), (2.5, 1200.0));
        assert!(!o.accept_broken_ok);
        assert_eq!(
            o.auto_cooling,
            Some(AutoCooling {
                on_ms: 600_000,
                off_ms: 60_000
            })
        );
        assert_eq!(o.status_query_ms, 50);
        assert_eq!(FirmwareKind::from(s.machine.firmware), FirmwareKind::Marlin);
        for (f, k) in [
            (Firmware::Grbl, FirmwareKind::Grbl),
            (Firmware::Smoothie, FirmwareKind::Smoothie),
            (Firmware::VigoWork, FirmwareKind::VigoWork),
        ] {
            assert_eq!(FirmwareKind::from(f), k);
        }
        for (a, b) in [
            (Streaming::Buffered, StreamingMode::Buffered),
            (Streaming::Synchronous, StreamingMode::Synchronous),
            (Streaming::RepeatOnError, StreamingMode::RepeatOnError),
        ] {
            assert_eq!(StreamingMode::from(a), b);
        }
    }

    #[test]
    fn stores_and_cache() {
        let store = MemoryStore::default();
        assert_eq!(Settings::load(&store).unwrap(), Settings::default());
        let mut s = Settings::default();
        s.jog.step_mm = 0.5;
        s.save(&store).unwrap();
        assert_eq!(Settings::load(&store).unwrap().jog.step_mm, 0.5);
        let mut c = MachineCache::default();
        c.extra.insert("a".into(), "b".into());
        c.laser_life
            .push(freekerf_protocol::LaserLifeCounter::new("id", "Default"));
        c.version = Some(freekerf_protocol::FirmwareVersion::with_build(1, 1, 'f'));
        let mut table = freekerf_protocol::GrblSettings::new(c.version.clone());
        table.set(110, "6000");
        c.settings = Some(table);
        assert_eq!(MachineCache::from_json(&c.to_json()), c);
        assert_eq!(MachineCache::from_json("garbage ="), MachineCache::default());
        assert!(json_schema().contains("\"MachineSettings\""));
    }
}
