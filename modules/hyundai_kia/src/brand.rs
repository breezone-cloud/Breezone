//! What the European clouds of Hyundai and Kia ask of their app: the same values for everyone, as
//! published by hyundai_kia_connect_api (MIT).

pub struct Brand {
    pub id: &'static str,
    pub name: &'static str,
    /// The cars: `https://{api}:8080`.
    pub api: &'static str,
    pub service: &'static str,
    pub app: &'static str,
    pub cfb: &'static str,
    pub push: &'static str,
    pub login: &'static str,
    pub client: &'static str,
    pub redirect: &'static str,
    pub cci: &'static str,
    pub package: &'static str,
    /// Pieces of the key that signs the sign-in: they change with the versions of the app.
    pub sign: &'static str,
}

const HYUNDAI: Brand = Brand {
    id: "hyundai",
    name: "Hyundai",
    api: "https://prd.eu-ccapi.hyundai.com:8080",
    service: "6d477c38-3ca4-4cf3-9557-2a1929a94654",
    app: "014d2225-8495-4735-812d-2616334fd15d",
    cfb: "RFtoRq/vDXJmRndoZaZQyfOot7OrIqGVFj96iY2WL3yyH5Z/pUvlUhqmCxD2t+D65SQ=",
    push: "GCM",
    login: "https://idpconnect-eu.hyundai.com",
    client: "4f4953b5-02e1-4dbc-8599-87e983ee1be5",
    redirect: "https://oneapp.hyundai.com/redirect",
    cci: "https://cci-api-eu.hyundai.com",
    package: "com.hyundai.oneapp.eu",
    sign: "OsZDfDuCyVXyfqjCoA2JbX2MrLpGwNBC",
};

const KIA: Brand = Brand {
    id: "kia",
    name: "Kia",
    api: "https://prd.eu-ccapi.kia.com:8080",
    service: "fdc85c00-0a2f-4c64-bcb4-2cfb1500730a",
    app: "a2b8469b-30a3-4361-8e13-6fceea8fbe74",
    cfb: "wLTVxwidmH8CfJYBWSnHD6E0huk0ozdiuygB4hLkM5XCgzAL1Dk5sE36d/bx5PFMbZs=",
    push: "APNS",
    login: "https://idpconnect-eu.kia.com",
    client: "01b36c86-79e8-486c-8009-15f2ad88d670",
    redirect: "https://oneapp.kia.com/redirect",
    cci: "https://cci-api-eu.kia.com",
    package: "com.kia.oneapp.eu",
    sign: "yb4Z1n2nlKeukNilE7QEdbKB34nStPVa",
};

pub fn of(id: &str) -> &'static Brand {
    if id == "kia" {
        &KIA
    } else {
        &HYUNDAI
    }
}
