use super::*;
use breezone_module_sdk::testing;
use cbc::cipher::BlockModeEncrypt;

const KEY: &str = "aoWJM1kpL79MN2dPMlL5ysQv/APG+HAv+x3HDk0yuT3gMfgA3mLuil4O3d+q6CcyU+D1Hoir38soKoZHshYFeQ==";

fn sealed(serial: &str) -> String {
    let text = json!({"serial": serial, "apPasswordHash": KEY}).to_string();
    let mut data = text.clone().into_bytes();
    data.resize(text.len() + 16, 0);
    let key: Vec<u8> = (1..=32).collect();
    STANDARD.encode(cbc::Encryptor::<Aes256>::new_from_slices(&key, &[0; 16]).unwrap().encrypt_padded::<Pkcs7>(&mut data, text.len()).unwrap())
}

fn cloud() {
    testing::reset();
    testing::answer("GET", "/Android/version", 200, "\"5.0.21061\"");
    testing::answer_json("POST", "/email/userstatus?country=FR", &json!({"accountStatus": "ACTIVE"}));
    testing::answer_json("POST", "/email/auth?country=FR", &json!({"challengeId": "2b289d7f"}));
    testing::respond("POST", "/email/verify", |_, body| {
        let asked: Value = serde_json::from_slice(body).unwrap();
        let right = asked == json!({"email": "user@example.com", "password": "secret", "challengeId": "2b289d7f", "otpCode": "123456"});
        let (status, body) = if right { (200, json!({"token": "BEARER", "tokenType": "Bearer"})) } else { (400, json!({"Message": "Unable to authenticate user."})) };
        host::Answer { status, headers: vec![], body: body.to_string().into_bytes() }
    });
    testing::respond("GET", "/manifest", |headers, _| {
        let known = headers.contains(&("Authorization", "Bearer BEARER"));
        let list = json!([
            {"Serial": "NK6-CN-HAA0000A", "Name": "Salon", "Version": "10.01.01CN", "LocalCredentials": sealed("NK6-CN-HAA0000A"), "ProductType": "475"},
            {"Serial": "JH1-US-HBB1111A", "Name": "Robot", "Version": "11.02.02", "LocalCredentials": sealed("JH1-US-HBB1111A"), "ProductType": "N223"},
            {"Serial": "YS4-EU-MCA0660A", "Name": "Lampe", "Version": "13.80.22", "LocalCredentials": null, "ProductType": "552"},
        ]);
        host::Answer { status: if known { 200 } else { 401 }, headers: vec![], body: if known { list.to_string().into_bytes() } else { vec![] } }
    });
}

fn kept() -> Value {
    host::account("dyson_cloud").unwrap()
}

#[test]
fn the_code_then_the_keys() {
    cloud();
    testing::account("dyson_cloud", &json!({"email": "user@example.com", "password": "secret"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m == SENT));
    let mut a = kept();
    assert_eq!(a["resume"], true, "the challenge goes with the code");
    a["code"] = json!("000000");
    testing::account("dyson_cloud", &a);
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m == REFUSED));
    a["code"] = json!("123456");
    testing::account("dyson_cloud", &a);
    Account::check().unwrap();
    let a = kept();
    assert_eq!(a["devices"], json!({"NK6-CN-HAA0000A": {"name": "Salon", "type": "475", "key": KEY}}));
    assert_eq!(a["shown"], json!({"devices": ["Salon"], "not_handled": ["Robot", "Lampe"]}));
    assert!(["password", "code", "challenge"].iter().all(|k| a[*k].is_null()));
    // Checked again: the session is enough, no other code.
    let codes = || testing::requests().iter().filter(|r| r.contains("/email/auth")).count();
    let before = codes();
    Account::check().unwrap();
    assert_eq!(codes(), before);
}

#[test]
fn an_expired_session_asks_for_another_code() {
    cloud();
    testing::account("dyson_cloud", &json!({"email": "user@example.com", "email_used": "user@example.com", "token": "OLD"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m == SENT));
    assert_eq!(kept()["challenge"], "2b289d7f");
    // Without the password, the code is not enough.
    let mut a = kept();
    a["code"] = json!("123456");
    testing::account("dyson_cloud", &a);
    assert!(matches!(Account::check(), Err(Error::Invalid(_))));
}

#[test]
fn an_unknown_account_is_told() {
    cloud();
    testing::answer_json("POST", "/email/userstatus?country=FR", &json!({"accountStatus": "UNREGISTERED"}));
    testing::account("dyson_cloud", &json!({"email": "other@example.com", "password": "secret"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m == UNKNOWN));
}

#[test]
fn the_type_of_the_topics() {
    for (m, kind) in [
        (json!({"ProductType": "438", "Version": "438KPF.00.01.003.0011"}), "438K"),
        (json!({"ProductType": "438", "Version": "ECG2PF.30.06.003.0002"}), "438"),
        (json!({"ProductType": "358", "Version": "ECG2PF.30.06.003.0002"}), "358E"),
        (json!({"ProductType": "527", "variant": "m", "Version": "1.2"}), "527M"),
        (json!({"ProductType": "527", "type": "527E", "Version": "1.2"}), "527E"),
        (json!({"ProductType": "455A", "Version": "21.04.03"}), "455"),
        (json!({"ProductType": "664"}), "664"),
    ] {
        assert_eq!(type_of(&m), kind, "{m}");
    }
}
