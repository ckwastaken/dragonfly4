use webkit6::{URISchemeRequest, URISchemeResponse, WebContext};

pub mod pkg;
pub mod system_data;

pub fn initalization_logic(context: WebContext) {

    if let Some(security_manager) = context.security_manager() {
        security_manager.register_uri_scheme_as_secure("pkg");
        security_manager.register_uri_scheme_as_cors_enabled("pkg");
    }

    context.register_uri_scheme("pkg", pkg::create_app_scheme_handler("resources/fly_root/Applications"));

    //--------------------//

    if let Some(security_manager) = context.security_manager() {
        security_manager.register_uri_scheme_as_secure("system-data");
        security_manager.register_uri_scheme_as_cors_enabled("system-data");
    }

    context.register_uri_scheme("system-data", system_data::create_app_scheme_handler());

}