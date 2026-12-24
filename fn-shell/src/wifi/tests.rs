use super::*;

fn ap(ssid: &[u8], rsn: u32, strength: u8, suffix: u32) -> Ap {
    Ap {
        path: ObjectPath::try_from(format!(
            "/org/freedesktop/NetworkManager/AccessPoint/{suffix}"
        ))
        .unwrap(),
        key: ApKey {
            ssid: ssid.to_vec(),
            flags: u32::from(rsn != 0),
            wpa: 0,
            rsn,
            mode: 2,
        },
        strength,
        bssid: format!("12:34:56:78:90:{suffix:02X}"),
        freq: 2412,
    }
}

#[test]
fn dedup_never_crosses_security_or_raw_ssid() {
    let open = ap(b"Cafe", 0, 95, 1);
    let protected = ap(b"Cafe", PSK, 45, 2);
    let same = ap(b"Cafe", PSK, 42, 3);
    assert_ne!(open.key.id(), protected.key.id());
    assert_eq!(protected.key.id(), same.key.id());
    assert_ne!(
        ap(b"\xff", PSK, 45, 4).key.id(),
        ap(b"\xfe", PSK, 45, 5).key.id()
    );
    assert_eq!(protected.key.access(), Access::Password);
    assert_eq!(open.key.access(), Access::Ready);
    assert_eq!(ap(b"Cafe", EAP, 45, 6).key.access(), Access::Settings);
}

fn saved(ssid: &[u8], key_mgmt: &str) -> Settings {
    let mut settings = Settings::from([
        (
            "connection".into(),
            Dict::from([
                ("id".into(), "Profile label unrelated to SSID".to_variant()),
                ("uuid".into(), "aaaa-bbbb".to_variant()),
                ("type".into(), WIFI_SETTING.to_variant()),
            ]),
        ),
        (
            WIFI_SETTING.into(),
            Dict::from([("ssid".into(), ssid.to_variant())]),
        ),
    ]);
    if !key_mgmt.is_empty() {
        settings.insert(
            SEC_SETTING.into(),
            Dict::from([("key-mgmt".into(), key_mgmt.to_variant())]),
        );
    }
    settings
}

#[test]
fn profile_match_uses_raw_ssid_authentication_and_bssid() {
    let mut profile = saved(b"Cafe", "wpa-psk");
    let ap1 = ap(b"Cafe", PSK, 50, 1);
    profile.get_mut(WIFI_SETTING).unwrap().insert(
        "bssid".into(),
        vec![0x12u8, 0x34, 0x56, 0x78, 0x90, 0x01].to_variant(),
    );
    let profile = Profile::parse(ObjectPath::try_from("/profile/one").unwrap(), profile).unwrap();
    assert!(profile.matches(&ap1));
    assert!(!profile.matches(&ap(b"Cafe", 0, 50, 1)));
    assert!(!profile.matches(&ap(b"Cafe", EAP, 50, 1)));
    assert!(!profile.matches(&ap(b"Cafe", PSK, 50, 2)));
    assert!(!profile.matches(&ap(b"CafE", PSK, 50, 1)));
    assert_eq!(profile.access(), Access::Ready);
}

#[test]
fn wpa_personal_profile_matches_sae_only_on_its_configured_band() {
    let mut settings = saved(b"Cafe", "wpa-psk");
    settings
        .get_mut(WIFI_SETTING)
        .unwrap()
        .insert("band".into(), "6GHz".to_variant());
    let profile = Profile::parse(ObjectPath::try_from("/profile/one").unwrap(), settings).unwrap();
    let mut ap = ap(b"Cafe", SAE, 50, 2);
    assert!(!profile.matches(&ap));
    ap.freq = 5955;
    assert!(profile.matches(&ap));
}

#[test]
fn rows_keep_active_ap_and_separate_a_same_name_open_network() {
    let p = Profile::parse(
        ObjectPath::try_from("/profile/one").unwrap(),
        saved(b"Cafe", "wpa-psk"),
    )
    .unwrap();
    let mut device = Device {
        path: ObjectPath::try_from("/device/one").unwrap(),
        iface: "wlan-test".into(),
        mac: String::new(),
        bitrate: 0,
        state: 100,
        available: vec![p.path.clone()],
        aps: vec![
            ap(b"Cafe", PSK, 45, 1),
            ap(b"Cafe", PSK, 94, 2),
            ap(b"Cafe", 0, 82, 3),
            ap(b"Cafe", 0, 90, 4),
        ],
        active: Some(Active {
            path: ObjectPath::try_from("/active/one").unwrap(),
            profile: Some(p.path.clone()),
            uuid: p.uuid.clone(),
            name: "Cafe".into(),
            state: 2,
            ap: Some(
                ObjectPath::try_from("/org/freedesktop/NetworkManager/AccessPoint/1").unwrap(),
            ),
            ip4: None,
            ip6: None,
        }),
    };
    let profiles = [p];
    let items = rows(":1.2", &profiles, std::slice::from_ref(&device));
    assert_eq!(items.len(), 2);
    let secured = items.iter().find(|r| r.profile.is_some()).unwrap();
    assert_eq!(secured.shown_ap().unwrap().strength, 45);
    assert_eq!(
        items
            .iter()
            .find(|r| r.profile.is_none())
            .unwrap()
            .shown_ap()
            .unwrap()
            .strength,
        90
    );
    device.active.as_mut().unwrap().uuid = "a-different-profile".into();
    let items = rows(":1.2", &profiles, std::slice::from_ref(&device));
    assert!(
        items
            .iter()
            .find(|r| r.profile.is_some())
            .unwrap()
            .active
            .is_none()
    );
}

#[test]
fn addresses_validate_family_and_prefix() {
    let entry = |address: &str, prefix: u32| {
        Dict::from([
            ("address".into(), address.to_variant()),
            ("prefix".into(), prefix.to_variant()),
        ])
    };
    let dict = Dict::from([(
        "AddressData".into(),
        vec![
            entry("192.0.2.4", 24),
            entry("192.0.2.5", 33),
            entry("2001:db8::1", 64),
            entry("invalid", 24),
        ]
        .to_variant(),
    )]);
    assert_eq!(addresses(&dict, true), ["192.0.2.4/24"]);
    assert_eq!(addresses(&dict, false), ["2001:db8::1/64"]);
}

#[test]
fn temporary_personal_settings_keep_secret_off_disk_and_do_not_edit_profile() {
    let mut saved = saved(b"Cafe", "wpa-psk");
    saved
        .get_mut(SEC_SETTING)
        .unwrap()
        .insert("psk-flags".into(), 2u32.to_variant());
    let profile = Profile::parse(ObjectPath::try_from("/profile/one").unwrap(), saved).unwrap();
    let ap = ap(b"Cafe", PSK, 50, 1);
    assert_eq!(profile.access(), Access::Password);
    let (settings, options) =
        temporary(Some(&profile), &ap.key, Some("not-a-real-password")).unwrap();
    assert_eq!(
        get::<String>(&options, "persist").as_deref(),
        Some("volatile")
    );
    assert!(!settings["connection"].contains_key("uuid"));
    assert_eq!(get::<u32>(&settings[SEC_SETTING], "psk-flags"), Some(2));
    assert!(!profile.settings[SEC_SETTING].contains_key("psk"));
    assert!(temporary(None, &ap.key, Some("short")).is_err());
    assert!(temporary(None, &ap.key, None).is_err());
}
