//! Read-only device and local Logitech profile inspection. Never activates bindings.
use anyhow::{Context, Result};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Default, Serialize)]
pub struct LogitechMacro {
    pub name: String,
    pub kind: String,
    pub keys: Vec<String>,
    pub modifiers: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Assignment {
    pub mode: u8,
    pub control: String,
    pub macro_id: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct LogitechProfile {
    pub name: String,
    pub source: PathBuf,
    pub macros: BTreeMap<String, LogitechMacro>,
    pub assignments: Vec<Assignment>,
}

pub fn parse_logitech(text: &str, source: &Path) -> Result<Vec<LogitechProfile>> {
    use xml::reader::{EventReader, XmlEvent};
    let mut profiles = Vec::new();
    let mut profile: Option<LogitechProfile> = None;
    let mut current_macro: Option<(String, LogitechMacro)> = None;
    let mut g13_assignments = false;
    let mut elements = Vec::<String>::new();
    for event in EventReader::from_str(text) {
        match event? {
            XmlEvent::StartElement {
                name, attributes, ..
            } => {
                let tag = name.local_name;
                let attr = |key: &str| {
                    attributes
                        .iter()
                        .find(|a| a.name.local_name == key)
                        .map(|a| a.value.as_str())
                };
                match tag.as_str() {
                    "profile" => {
                        anyhow::ensure!(profile.is_none(), "Nested Logitech profile");
                        profile = Some(LogitechProfile {
                            name: attr("name").unwrap_or("Unbenannt").into(),
                            source: source.into(),
                            ..Default::default()
                        });
                    }
                    "macro" if profile.is_some() => {
                        current_macro = Some((
                            attr("guid").context("Macro without GUID")?.into(),
                            LogitechMacro {
                                name: attr("name").unwrap_or("").into(),
                                ..Default::default()
                            },
                        ));
                    }
                    "assignments" => {
                        g13_assignments = matches!(
                            attr("devicecategory"),
                            Some(
                                "Logitech.Gaming.LeftHandedController"
                                    | "Logitech.Gaming.LeftHandedController.G13"
                            )
                        );
                    }
                    "assignment" if g13_assignments && attr("backup") != Some("true") => {
                        let p = profile.as_mut().context("Assignment outside profile")?;
                        let mode: u8 = attr("shiftstate")
                            .context("Assignment without mode")?
                            .parse()?;
                        let control = attr("contextid")
                            .context("Assignment without control")?
                            .to_owned();
                        anyhow::ensure!(
                            !p.assignments
                                .iter()
                                .any(|a| a.mode == mode && a.control == control),
                            "Ambiguous assignment: M{mode} {control}"
                        );
                        p.assignments.push(Assignment {
                            mode,
                            control,
                            macro_id: attr("macroguid")
                                .context("Assignment without macro")?
                                .into(),
                        });
                    }
                    _ => {}
                }
                if let Some((_, action)) = &mut current_macro {
                    if elements.last().is_some_and(|s| s == "macro") {
                        action.kind = tag.clone();
                    }
                    if elements.iter().any(|s| s == "keystroke") {
                        match (tag.as_str(), attr("value")) {
                            ("key", Some(value)) => action.keys.push(value.into()),
                            ("modifier", Some(value)) => action.modifiers.push(value.into()),
                            _ => {}
                        }
                    }
                }
                elements.push(tag);
            }
            XmlEvent::EndElement { name } => {
                match name.local_name.as_str() {
                    "macro" => {
                        if let Some((id, action)) = current_macro.take() {
                            profile
                                .as_mut()
                                .context("Macro outside profile")?
                                .macros
                                .insert(id, action);
                        }
                    }
                    "assignments" => g13_assignments = false,
                    "profile" => {
                        if let Some(mut p) = profile.take() {
                            for a in &p.assignments {
                                anyhow::ensure!(
                                    p.macros.contains_key(&a.macro_id),
                                    "Missing macro for {}",
                                    a.control
                                );
                            }
                            p.macros
                                .retain(|id, _| p.assignments.iter().any(|a| &a.macro_id == id));
                            if !p.assignments.is_empty() {
                                profiles.push(p);
                            }
                        }
                    }
                    _ => {}
                }
                elements.pop();
            }
            _ => {}
        }
    }
    Ok(profiles)
}

#[derive(Debug, Serialize)]
pub struct Snapshot {
    pub usb: std::result::Result<serde_json::Value, String>,
    pub profiles: Vec<LogitechProfile>,
    pub warnings: Vec<String>,
}

pub fn read_all() -> Snapshot {
    let usb = read_usb().map_err(|e| format!("{e:#}"));
    let mut profiles = Vec::new();
    let mut warnings = Vec::new();
    #[cfg(windows)]
    let path = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|p| p.join("Logitech/Logitech Gaming Software/profiles"));
    #[cfg(target_os = "linux")]
    let path = std::env::current_dir().ok().map(|p| p.join("logitech-profiles"));
    let load = (|| -> Result<()> {
        let path = path.context("Logitech-Profilordner ist nicht verfügbar")?;
        #[cfg(target_os = "linux")]
        anyhow::ensure!(path.is_dir(), "Für den Import Logitech-XML-Dateien in {} ablegen oder vorhandene G13-TOML-Profile übernehmen.",path.display());
        let mut files: Vec<_> = std::fs::read_dir(&path)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("xml"))
            })
            .collect();
        files.sort();
        for file in files {
            let result = std::fs::read_to_string(&file)
                .map_err(anyhow::Error::from)
                .and_then(|text| parse_logitech(&text, &file));
            match result {
                Ok(mut found) => profiles.append(&mut found),
                Err(e) => warnings.push(format!("{}: {e}", file.display())),
            }
        }
        Ok(())
    })();
    if let Err(e) = load {
        warnings.push(format!("Logitech-Profile: {e:#}"));
    }
    Snapshot {
        usb,
        profiles,
        warnings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const PROFILE: &str = r#"<profiles><profile name="Test &amp; Spiel"><macros>
      <macro guid="a" name="X"><keystroke><key value="Q"/></keystroke></macro>
      <macro guid="b" name="STRG + 2"><keystroke><key value="2"/><modifier value="LCTRL"/></keystroke></macro>
      </macros><assignments devicecategory="Logitech.Gaming.LeftHandedController">
      <assignment shiftstate="1" contextid="G17" macroguid="a"/>
      <assignment shiftstate="2" contextid="G17" macroguid="b"/>
      <assignment shiftstate="3" contextid="G29" macroguid="a"/>
      <assignment backup="true" shiftstate="1" contextid="G17" macroguid="b"/>
      </assignments><assignments devicecategory="Logitech.Gaming.Mouse.G600">
      <assignment shiftstate="1" contextid="G17" macroguid="b"/>
      </assignments></profile></profiles>"#;

    #[test]
    fn preserves_real_key_separately_from_custom_action_name() {
        let profiles = parse_logitech(PROFILE, Path::new("test.xml")).unwrap();
        assert_eq!(profiles.len(), 1);
        let p = &profiles[0];
        assert_eq!(p.name, "Test & Spiel");
        assert_eq!(p.macros["a"].name, "X");
        assert_eq!(p.macros["a"].keys, ["Q"]);
        assert_eq!(p.macros["b"].modifiers, ["LCTRL"]);
    }

    #[test]
    fn separates_m_modes_and_ignores_mouse_and_backup_assignments() {
        let profiles = parse_logitech(PROFILE, Path::new("test.xml")).unwrap();
        assert_eq!(profiles.len(), 1);
        let a = &profiles[0].assignments;
        assert_eq!(a.len(), 3);
        assert_eq!((a[0].mode, a[0].control.as_str()), (1, "G17"));
        assert_eq!((a[1].mode, a[1].macro_id.as_str()), (2, "b"));
        assert_eq!((a[2].mode, a[2].control.as_str()), (3, "G29"));
    }

    #[test]
    fn rejects_broken_xml_and_ambiguous_assignments() {
        assert!(parse_logitech("<profile>", Path::new("test.xml")).is_err());
        let duplicate = PROFILE.replace("backup=\"true\"", "backup=\"false\"");
        assert!(parse_logitech(&duplicate, Path::new("test.xml")).is_err());
    }
}

pub fn read_usb() -> Result<serde_json::Value> {
    use serde_json::json;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let mut results = Vec::new();
    for device in rusb::devices()?.iter() {
        let desc = device.device_descriptor()?;
        if desc.vendor_id() != 0x046d || desc.product_id() != 0xc21c {
            continue;
        }
        let handle = device
            .open()
            .context("G13 USB handle could not be opened")?;
        let timeout = Duration::from_millis(1500);
        let mut interfaces = Vec::new();
        let config = device.active_config_descriptor()?;
        for interface in config.interfaces() {
            for alt in interface.descriptors() {
                let mut report_descriptor = vec![0u8; 4096];
                let report = match handle.read_control(
                    0x81,
                    0x06,
                    0x2200,
                    u16::from(alt.interface_number()),
                    &mut report_descriptor,
                    timeout,
                ) {
                    Ok(n) => {
                        report_descriptor.truncate(n);
                        json!({"bytes":n,"hex":report_descriptor.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(" ")})
                    }
                    Err(error) => json!({"error":error.to_string()}),
                };
                interfaces.push(json!({
                    "number":alt.interface_number(), "alternate":alt.setting_number(),
                    "class":alt.class_code(), "subclass":alt.sub_class_code(), "protocol":alt.protocol_code(),
                    "hid_report_descriptor":report,
                    "endpoints":alt.endpoint_descriptors().map(|ep|json!({
                        "address":format!("0x{:02x}",ep.address()),"direction":format!("{:?}",ep.direction()),
                        "transfer":format!("{:?}",ep.transfer_type()),"max_packet":ep.max_packet_size(),"interval":ep.interval()
                    })).collect::<Vec<_>>()
                }));
            }
        }
        let mut input = [0u8; 8];
        let current_input = match handle.read_control(0xa1, 0x01, 0x0101, 0, &mut input, timeout) {
            Ok(n) => {
                json!({"report":input[..n].iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(" "),"bytes":n})
            }
            Err(error) => json!({"error":error.to_string()}),
        };
        let mut features = serde_json::Map::new();
        // Readback requests used by the Linux G13 driver; no SET_REPORT.
        for (name, id) in [("backlight_rgb", 7u16), ("mkey_leds", 5u16)] {
            let mut bytes = [0u8; 5];
            let data = match handle.read_control(0xa1, 0x01, 0x0300 | id, 0, &mut bytes, timeout) {
                Ok(n) => json!({"bytes":n,"data":bytes[..n].to_vec()}),
                Err(error) => json!({"error":error.to_string()}),
            };
            features.insert(name.into(), data);
        }
        results.push(json!({
            "vendor_id":"046d","product_id":"c21c",
            "manufacturer":handle.read_manufacturer_string_ascii(&desc).ok(),
            "product":handle.read_product_string_ascii(&desc).ok(),
            "serial":handle.read_serial_number_string_ascii(&desc).ok(),
            "usb_version":desc.usb_version().to_string(),"device_release":desc.device_version().to_string(),
            "speed":format!("{:?}",device.speed()),"bus":device.bus_number(),"address":device.address(),
            "configuration":config.number(),"max_power_ma":config.max_power(),
            "interfaces":interfaces,"current_input":current_input,"features":features,
        }));
    }
    anyhow::ensure!(!results.is_empty(), "No Logitech G13 (046d:c21c) found");
    let report = json!({"read_only":true,"unix_timestamp":stamp,"devices":results});
    Ok(report)
}
