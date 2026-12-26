//! What a new line of a meter stands for on the energy page.

use breezone_server::db;

async fn role_of(db: &db::Db, source_ref: &str) -> Option<String> {
    db::list_devices(db).await.unwrap().into_iter().find(|d| d.source_ref == source_ref).unwrap().role
}

#[tokio::test]
async fn a_new_line_of_a_meter_is_a_consumption_once_the_home_has_its_grid() {
    let dir = breezone_server::scratch::dir().join(format!("breezone-energy-lines-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let db = db::connect(&dir.join("breezone.db")).await.unwrap();
    let meter = db::insert_source(&db, "shelly", "Compteur", "{}").await.unwrap();
    let node = db::insert_source(&db, breezone_server::node_devices::NODE_DRIVER, "Chalet", "{}").await.unwrap();

    // The first line: the home has no grid yet, it is left to the user (it may be the grid).
    db::ensure_source_device(&db, meter, "shelly", "em1:0", "energy.power", "Général").await.unwrap();
    assert_eq!(role_of(&db, &format!("{meter}/em1:0")).await, None);

    // The grid of another home (a server linked to this one) is not this home's.
    db::ensure_source_device(&db, node, breezone_server::node_devices::NODE_DRIVER, "7", "energy.power", "Réseau du chalet").await.unwrap();
    let remote = db::list_devices(&db).await.unwrap().into_iter().find(|d| d.source_ref == format!("{node}/7")).unwrap();
    db::set_device_role(&db, remote.id, Some("grid"), None, None).await.unwrap();
    db::ensure_source_device(&db, meter, "shelly", "em1:1", "energy.power", "Four").await.unwrap();
    assert_eq!(role_of(&db, &format!("{meter}/em1:1")).await, None, "another home's grid counts for nothing here");

    // Once this home has its grid, a new line shows at once.
    let general = db::list_devices(&db).await.unwrap().into_iter().find(|d| d.source_ref == format!("{meter}/em1:0")).unwrap();
    db::set_device_role(&db, general.id, Some("grid"), None, None).await.unwrap();
    db::ensure_source_device(&db, meter, "shelly", "em1:2", "energy.power", "Clim").await.unwrap();
    assert_eq!(role_of(&db, &format!("{meter}/em1:2")).await.as_deref(), Some("consumption"));
    // Not a device of another home, nor anything but a measure.
    db::ensure_source_device(&db, node, breezone_server::node_devices::NODE_DRIVER, "8", "energy.power", "Four du chalet").await.unwrap();
    assert_eq!(role_of(&db, &format!("{node}/8")).await, None);
    db::ensure_source_device(&db, meter, "shelly", "switch:0", "switch", "Prise").await.unwrap();
    assert_eq!(role_of(&db, &format!("{meter}/switch:0")).await, None);

    // A line seen again keeps what the user chose.
    db::set_device_role(&db, general.id, Some("grid"), None, None).await.unwrap();
    let four = db::list_devices(&db).await.unwrap().into_iter().find(|d| d.source_ref == format!("{meter}/em1:1")).unwrap();
    db::ensure_source_device(&db, meter, "shelly", "em1:1", "energy.power", "Four renommé").await.unwrap();
    assert_eq!(role_of(&db, &four.source_ref).await, None);
    let _ = std::fs::remove_dir_all(&dir);
}
