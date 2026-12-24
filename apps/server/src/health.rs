/// The foundation has no runtime dependencies. Add bounded dependency
/// probes to readiness when persistence becomes part of the server.
pub const PROBES: [(&str, &str); 2] = [("/health/live", "live"), ("/health/ready", "ready")];
pub const NO_CONTENT: u16 = 204;
