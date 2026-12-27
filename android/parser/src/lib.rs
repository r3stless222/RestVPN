#[path = "../../../src-tauri/src/parser.rs"]
mod parser;
#[path = "../../../src-tauri/src/provider.rs"]
mod provider;
use jni::{
    objects::{JClass, JString},
    sys::jstring,
    JNIEnv,
};
use serde_json::json;

#[no_mangle]
pub extern "system" fn Java_app_restvpn_Profiles_parse(
    mut env: JNIEnv,
    _: JClass,
    raw: JString,
    extra: JString,
    source: JString,
    headers: JString,
) -> jstring {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let body: String = env.get_string(&raw).unwrap().into();
        let groups: String = env.get_string(&extra).unwrap().into();
        let url: String = env.get_string(&source).unwrap().into();
        let fields: String = env.get_string(&headers).unwrap().into();
        let mut nodes = parser::parse_payload(&body)?;
        nodes.retain(|node| !parser::hwid_notice(node));
        if nodes.is_empty() {
            return Err("Провайдер требует регистрацию устройства (HWID)".to_owned());
        }
        let complete = parser::expand(&mut nodes, &groups);
        nodes.retain(|n| !n.unsupported());
        if nodes.is_empty() && (complete || !groups.is_empty()) {
            return Err("Нет поддерживаемых серверов".into());
        }
        let metadata = url::Url::parse(&url).ok().map(|u| {
            let mut headers = http::HeaderMap::new();
            let pairs: std::collections::BTreeMap<String, String> =
                serde_json::from_str(&fields).unwrap_or_default();
            for (k, v) in pairs {
                if let (Ok(key), Ok(value)) = (
                    k.parse::<http::HeaderName>(),
                    v.parse::<http::HeaderValue>(),
                ) {
                    headers.insert(key, value);
                }
            }
            provider::parse(&headers, &body, &u)
        });
        Ok(json!({"nodes":nodes, "complete":complete, "metadata":metadata}))
    }))
    .unwrap_or_else(|_| Err("Ошибка чтения подписки".into()))
    .unwrap_or_else(|e| json!({"error":e}));
    env.new_string(result.to_string())
        .map(|s| s.into_raw())
        .unwrap_or_default()
}
