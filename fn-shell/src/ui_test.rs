use super::*;

#[test]
#[ignore = "requires a running Wayland layer-shell session"]
fn panel_navigation_and_confirmation() {
    gtk::init().unwrap();
    let app = gtk::Application::builder()
        .application_id("io.fieldnotes.PanelTest")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(gio::Cancellable::NONE).unwrap();
    style();
    let p = Panel::open(&app, Mode::Wifi);
    let i = Item {
        id: "test".into(),
        title: "Field test".into(),
        subtitle: "WPA2".into(),
        icon: "network-wireless-symbolic".into(),
        connected: false,
        saved: false,
        out_of_range: false,
        secured: true,
        access: Access::Password,
        details: vec![],
    };
    p.snapshot.replace(Some(Snapshot {
        powered: true,
        items: vec![
            i.clone(),
            Item {
                saved: true,
                out_of_range: true,
                title: "Out of range".into(),
                ..i.clone()
            },
        ],
        status: "Test".into(),
    }));
    p.list();
    assert!(p.power.is_active() && p.scan.is_sensitive());
    let scroll = p
        .body
        .first_child()
        .unwrap()
        .downcast::<gtk::ScrolledWindow>()
        .unwrap();
    let rows = scroll.child().unwrap().first_child().unwrap();
    let saved = rows
        .last_child()
        .unwrap()
        .downcast::<gtk::Expander>()
        .unwrap();
    assert!(!saved.is_expanded());
    p.show_item(&i);
    assert!(p.detail.get() && !p.footer.is_visible());
    let field = p
        .body
        .last_child()
        .unwrap()
        .prev_sibling()
        .unwrap()
        .downcast::<gtk::PasswordEntry>()
        .unwrap();
    assert!(field.text().is_empty());
    p.confirm(Some(i));
    assert!(!p.busy.get() && !p.power.is_sensitive());
    p.back();
    p.power.set_active(false);
    assert!(p.detail.get() && !p.busy.get());
    p.back();
    assert!(p.power.is_active());
    let canceled = Rc::new(Cell::new(false));
    let seen = canceled.clone();
    p.busy.set(true);
    p.prompt(Prompt {
        kind: PromptKind::Confirm,
        message: "Test only".into(),
        reply: Box::new(move |result| seen.set(result.is_none())),
    });
    assert!(p.pending.borrow().is_some());
    p.dismiss();
    assert!(canceled.get());
    assert!(app.windows().is_empty());
}
