use crate::db::Db;
use crate::trae_api::TraeApi;

pub struct AppState {
    pub db: Db,
    pub api: TraeApi,
    pub checkin_lock: tokio::sync::Mutex<()>,
}
