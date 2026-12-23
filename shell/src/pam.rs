// Comprobación de la contraseña mediante PAM directamente (libpam), sin crates extra y sin bindgen. Su archivo
// de servicio está en ~/.local/state/aspire-shell/pam: solo pam_unix, sin registros de acceso (faillock no
// bloqueará la cuenta por un error tipográfico). El usuario no está en /etc/passwd (LDAP, SSSD, systemd-homed)
// pam_unix no lo sabe: para él — el servicio de acceso del sistema, como en otros paneles de bloqueo.

use std::ffi::{c_char, c_int, c_void, CString};

#[repr(C)]
struct PamMessage {
    msg_style: c_int,
    msg: *const c_char,
}

#[repr(C)]
struct PamResponse {
    resp: *mut c_char,
    resp_retcode: c_int,
}

#[repr(C)]
struct PamConv {
    conv: extern "C" fn(c_int, *mut *const PamMessage, *mut *mut PamResponse, *mut c_void) -> c_int,
    appdata_ptr: *mut c_void,
}

#[link(name = "pam")]
extern "C" {
    fn pam_start(service: *const c_char, user: *const c_char, conv: *const PamConv, pamh: *mut *mut c_void) -> c_int;
    fn pam_start_confdir(service: *const c_char, user: *const c_char, conv: *const PamConv, confdir: *const c_char, pamh: *mut *mut c_void) -> c_int;
    fn pam_authenticate(pamh: *mut c_void, flags: c_int) -> c_int;
    fn pam_acct_mgmt(pamh: *mut c_void, flags: c_int) -> c_int;
    fn pam_end(pamh: *mut c_void, status: c_int) -> c_int;
}

const PAM_SUCCESS: c_int = 0;
const PAM_BUF_ERR: c_int = 5;
const PAM_PROMPT_ECHO_OFF: c_int = 1;

extern "C" fn conv(n: c_int, msgs: *mut *const PamMessage, resp: *mut *mut PamResponse, data: *mut c_void) -> c_int {
    if n <= 0 || msgs.is_null() || resp.is_null() {
        return PAM_BUF_ERR;
    }
    unsafe {
        let arr = libc::calloc(n as usize, std::mem::size_of::<PamResponse>()) as *mut PamResponse;
        if arr.is_null() {
            return PAM_BUF_ERR;
        }
        let pass = data as *const c_char;
        for i in 0..n as isize {
            let m = *msgs.offset(i);
            if m.is_null() {
                continue;
            }
            let style = (*m).msg_style;
            // la contraseña solo se entrega en una solicitud oculta (PAM_PROMPT_ECHO_OFF), no en una abierta (OTP/challenge)
            if style == PAM_PROMPT_ECHO_OFF {
                let dup = libc::strdup(pass);
                if dup.is_null() {
                    for j in 0..i {
                        let p = (*arr.offset(j)).resp;
                        if !p.is_null() {
                            let len = libc::strlen(p);
                            aspire_px::ui::wipe_bytes(std::slice::from_raw_parts_mut(p as *mut u8, len));
                            libc::free(p as *mut c_void);
                        }
                    }
                    libc::free(arr as *mut c_void);
                    return PAM_BUF_ERR;
                }
                (*arr.offset(i)).resp = dup;
            }
        }
        *resp = arr;
    }
    PAM_SUCCESS
}

const SERVICE: &str = "# aspire-shell lock: password check only\nauth required pam_unix.so\n";

/// usuario registrado en /etc/passwd: su contraseña la conoce pam_unix
fn local_user(name: &[u8]) -> bool {
    let Ok(t) = std::fs::read("/etc/passwd") else { return true };
    t.split(|b| *b == b'\n').any(|l| l.len() > name.len() && l.starts_with(name) && l[name.len()] == b':')
}

/// servicio de acceso del sistema para usuarios no locales: el primero que exista en el sistema
fn system_service() -> Option<&'static str> {
    ["system-local-login", "login"].into_iter().find(|s| ["/etc/pam.d", "/usr/lib/pam.d", "/usr/etc/pam.d"].iter().any(|d| std::path::Path::new(d).join(s).exists()))
}

pub fn check(password: &str) -> bool {
    let dir = crate::config::state_dir().join("pam");
    let Some(uname) = aspire_px::paths::passwd_name(unsafe { libc::getuid() }) else { return false };
    let Ok(user) = CString::new(uname) else { return false };
    let mut sys = if local_user(user.to_bytes()) { None } else { system_service() };
    if sys.is_none() {
        let f = dir.join("aspire-lock");
        let ready = std::fs::create_dir_all(&dir).is_ok()
            && (std::fs::read_to_string(&f).is_ok_and(|t| t == SERVICE) || std::fs::write(&f, SERVICE).is_ok());
        // un $HOME vacío o de solo lectura no debe bloquear al usuario de golpe: revertimos al PAM del sistema
        if !ready {
            sys = system_service();
        }
    }
    let (Ok(svc), Ok(pass), Ok(cdir)) = (CString::new(sys.unwrap_or("aspire-lock")), CString::new(password), CString::new(dir.to_string_lossy().as_bytes())) else { return false };
    let c = PamConv { conv, appdata_ptr: pass.as_ptr() as *mut c_void };
    let mut h: *mut c_void = std::ptr::null_mut();
    unsafe {
        let started = if sys.is_some() { pam_start(svc.as_ptr(), user.as_ptr(), &c, &mut h) } else { pam_start_confdir(svc.as_ptr(), user.as_ptr(), &c, cdir.as_ptr(), &mut h) };
        let ok = started == PAM_SUCCESS && {
            let mut r = pam_authenticate(h, 0);
            if r == PAM_SUCCESS && sys.is_some() {
                r = pam_acct_mgmt(h, 0);
            }
            pam_end(h, r);
            r == PAM_SUCCESS
        };
        // copia de la contraseña para PAM: se borra, y si PAM no arrancó
        let mut b = pass.into_bytes();
        aspire_px::ui::wipe_bytes(&mut b);
        ok
    }
}
