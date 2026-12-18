pub mod ionapi;
pub mod prefs;
pub mod token_manager;
pub mod prefetch_gate;

pub use ionapi::{IonapiConfig, RawIonapi, IonapiError, DEFAULT_REDIRECT_URI};
pub use prefs::{
    read_prefs_file, write_prefs_file, sync_cloudenv_prefs,
    read_connectivity_prefs, sync_connectivity_prefs,
};
pub use token_manager::{
    OAuth2TokenManager, TokenData, TokenStatus, TokenError, PendingAuthSession,
    extract_auth_code_from_input, parse_oob_uri, TOKEN_EXPIRY_BUFFER_SECONDS,
    generate_oauth_state, decode_jwt_exp, normalize_scope, strip_bearer_prefix,
    ln_studio_data_dir,
};
pub use prefetch_gate::{
    check_auth_status, format_auth_alert_banner, format_missing_ionapi_error, AuthStatusReport,
};
