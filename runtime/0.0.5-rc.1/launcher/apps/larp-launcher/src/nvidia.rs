use super::*;
pub fn check(root: &Path, game: &Map<String>, env: &Map<String>) -> Result<()> {
    let gen_name = env
        .get("LARP_FRAME_GENERATOR")
        .or_else(|| game.get("frame_generator"));
    if env
        .get("LARP_FG_BACKEND")
        .is_some_and(|s| s == "streamline")
        || gen_name.is_some_and(|s| s.eq_ignore_ascii_case("skodar"))
    {
        for leaf in [
            "sl.interposer.dll",
            "sl.common.dll",
            "sl.dlss_g.dll",
            "sl.pcl.dll",
            "sl.reflex.dll",
            "nvngx_dlssg.dll",
        ] {
            let path = inside(root, &Path::new("bin/streamline").join(leaf))?;
            verify(&path, leaf.starts_with("nvngx")).with_context(|| format!("invalid {leaf}"))?;
        }
    }
    let up = env
        .get("LARP_UPSCALER")
        .or_else(|| game.get("upscaler"))
        .map(|v| v.to_ascii_lowercase())
        .unwrap_or_default();
    for leaf in ["nvngx_dlss.dll", "nvngx_dlssd.dll", "nvngx_dlssg.dll"] {
        let p = inside(root, &Path::new("bin/dlss").join(leaf))?;
        if p.try_exists()?
            || leaf == "nvngx_dlss.dll" && up.starts_with("dlss")
            || leaf == "nvngx_dlssd.dll" && up == "dlss-rr"
        {
            verify(&p, true).with_context(|| format!("invalid {leaf}"))?;
        }
    }
    Ok(())
}
fn verify(p: &Path, nvidia: bool) -> Result<()> {
    use std::io::{Seek, SeekFrom};
    let mut f = fs::File::open(p)?;
    let mut header = [0u8; 64];
    f.read_exact(&mut header)?;
    ensure!(&header[..2] == b"MZ");
    let offset = u32::from_le_bytes(header[60..64].try_into()?) as u64;
    ensure!(offset >= 64);
    f.seek(SeekFrom::Start(offset))?;
    let mut nt = [0u8; 176];
    f.read_exact(&mut nt)?;
    ensure!(&nt[..6] == b"PE\0\0\x64\x86" && nt[23] & 0x20 != 0 && nt[24..26] == [11, 2]);
    if nvidia {
        let offset = u32::from_le_bytes(nt[168..172].try_into()?) as u64;
        let size = u32::from_le_bytes(nt[172..176].try_into()?) as u64;
        ensure!(offset > 0 && size >= 8 && offset + size <= f.metadata()?.len());
        #[cfg(windows)]
        signer(p)?;
    }
    Ok(())
}
#[cfg(windows)]
fn signer(p: &Path) -> Result<()> {
    use windows::{
        Win32::{
            Foundation::HWND,
            Security::{Cryptography::*, WinTrust::*},
        },
        core::{HSTRING, PCWSTR},
    };
    let name = HSTRING::from(p);
    let mut file = WINTRUST_FILE_INFO {
        cbStruct: size_of::<WINTRUST_FILE_INFO>() as _,
        pcwszFilePath: PCWSTR(name.as_ptr()),
        ..Default::default()
    };
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let mut data = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as _,
        dwUIChoice: WTD_UI_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL,
        ..Default::default()
    };
    unsafe {
        let ok = WinVerifyTrust(
            HWND::default(),
            &mut action,
            (&mut data as *mut WINTRUST_DATA).cast(),
        ) == 0;
        let result = (|| -> Result<()> {
            ensure!(ok, "Authenticode verification failed");
            let provider = WTHelperProvDataFromStateData(data.hWVTStateData);
            ensure!(!provider.is_null());
            let signer = WTHelperGetProvSignerFromChain(provider, 0, false, 0);
            ensure!(!signer.is_null());
            let cert = WTHelperGetProvCertFromChain(signer, 0)
                .as_ref()
                .context("signer certificate")?;
            let mut buf = [0u16; 256];
            let len = CertGetNameStringW(
                cert.pCert,
                CERT_NAME_SIMPLE_DISPLAY_TYPE,
                0,
                None,
                Some(&mut buf),
            ) as usize;
            ensure!(
                len > 1
                    && String::from_utf16(&buf[..len - 1])?
                        .eq_ignore_ascii_case("NVIDIA Corporation"),
                "expected NVIDIA Corporation"
            );
            Ok(())
        })();
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(
            HWND::default(),
            &mut action,
            (&mut data as *mut WINTRUST_DATA).cast(),
        );
        result
    }
}
#[test]
fn unsigned() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("nvngx_dlssg.dll");
    assert!(verify(&f, true).is_err());
    fs::write(&f, b"MZinvalid").unwrap();
    assert!(verify(&f, true).is_err())
}

#[test]
fn pins_executables_only() {
    let l = larp_settings::legacy::load().unwrap();
    assert_eq!(l.index.files.len(), 2);
    assert!(l.index.files.keys().all(|p| p.ends_with(".exe")));
}
#[cfg(windows)]
#[test]
fn different_publisher() {
    let os = std::env::var_os("SystemRoot").unwrap();
    let dll = PathBuf::from(os).join("System32/kernel32.dll");
    verify(&dll, false).unwrap();
    assert!(signer(&dll).is_err())
}
