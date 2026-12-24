//! Installs an app from a file: an APK, or an archive with one in several parts, like XAPK and
//! APKM. Only if it's signed by the one who has to. Android itself checks that nothing was
//! changed since then.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use zip::ZipArchive;

use crate::{Device, Error, Result};

/// How long Android may take for a step, with files of about a gigabyte.
const STEP: Duration = Duration::from_secs(10 * 60);
/// Every APK has one, and an archive with some doesn't.
const MANIFEST: &str = "AndroidManifest.xml";
/// More than any game has, so a broken archive can't fill the disk.
const MOST: u64 = 8_000_000_000;

/// The end of a zip file, and the most it can be away from the file's end.
const END: [u8; 4] = [0x50, 0x4b, 5, 6];
const END_SIZE: usize = 22;
const COMMENT: usize = 65_535;
/// What's at the end of a signing block, and the kinds of signatures in it: APK Signature
/// Scheme 2, 3 and 3.1. Android 7 and later always want one of them if there's one.
const MAGIC: &[u8; 16] = b"APK Sig Block 42";
const SCHEMES: [u32; 3] = [0x7109_871a, 0xf053_68c0, 0x1b93_ad61];

/// What an app's file has to be signed with: a certificate's SHA-256.
pub type Signer = [u8; 32];

impl Device {
    /// Installs an app, or updates it and keeps its data. `folder` is empty and for what's
    /// unpacked.
    pub async fn install(&self, file: &Path, folder: &Path, signer: Signer) -> Result<()> {
        let abis = self.text("getprop ro.product.cpu.abilist").await?;
        let (file, folder) = (file.to_path_buf(), folder.to_path_buf());
        let unpacked = tokio::task::spawn_blocking(move || {
            let abis: Vec<&str> = abis.split(',').map(str::trim).collect();
            let parts = parts(unpack(&file, &folder)?, &abis);
            for part in &parts {
                if !is_signed(part, signer)? {
                    return Err(Error::Odd("It isn't signed by the game's maker".into()));
                }
            }
            Ok(parts)
        });
        let parts = unpacked.await.map_err(|e| Error::Odd(e.to_string()))??;

        let said = self.package("install-create -r", None).await?;
        let session = said.split(['[', ']']).nth(1).map(String::from);
        let session = session.ok_or(Error::Odd(said))?;
        let done = async {
            for (i, part) in parts.iter().enumerate() {
                let size = part.metadata()?.len();
                let command = format!("install-write -S {size} {session} {i}.apk -");
                self.package(&command, Some(part)).await?;
            }
            self.package(&format!("install-commit {session}"), None)
                .await
        };
        let done = done.await;
        if done.is_err() {
            // It would take room until the device starts again.
            let abandon = format!("install-abandon {session}");
            let _ = self.package(&abandon, None).await;
        }
        done.map(drop)
    }

    /// One command of Android's package manager, which may read a file.
    async fn package(&self, command: &str, file: Option<&Path>) -> Result<String> {
        let mut stream = self.stream(&format!("exec:cmd package {command}")).await?;
        let work = async {
            if let Some(file) = file {
                let mut file = tokio::fs::File::open(file).await?;
                tokio::io::copy(&mut file, &mut stream).await?;
                stream.flush().await?;
            }
            let mut said = String::new();
            stream.read_to_string(&mut said).await?;
            Ok::<_, Error>(said.trim().to_owned())
        };
        let late = |_| Error::Odd("Installing takes too long".into());
        let said = tokio::time::timeout(STEP, work).await.map_err(late)??;
        if said.starts_with("Success") {
            Ok(said)
        } else {
            Err(Error::Odd(said))
        }
    }

    /// Which version of its files an app brings, and their folder's name on its server. `None` if
    /// it isn't installed or doesn't say.
    pub async fn content(&self, app: &str) -> Result<Option<(String, String)>> {
        #[derive(serde::Deserialize)]
        struct Files {
            version: String,
            sha: String,
        }
        let find = format!(
            "pm path {app} | sed s/package:// | while read -r part; do \
             unzip -p \"$part\" assets/fingerprint.json 2> /dev/null; done"
        );
        let said = self.run(&find).await?;
        let files: Option<Files> = serde_json::from_slice(&said).ok();
        Ok(files.map(|files| (files.version, files.sha)))
    }

    /// Shows an app's page in the Play Store.
    pub async fn open_store(&self, app: &str) -> Result<()> {
        let page = format!("market://details?id={app}");
        let view = "am start -a android.intent.action.VIEW -p com.android.vending";
        let said = self.text(&format!("{view} -d '{page}' 2>&1")).await?;
        if said.contains("Error") {
            return Err(Error::Odd("There's no Play Store".into()));
        }
        Ok(())
    }

    /// Opens an address in an app.
    pub async fn open_link(&self, app: &str, link: &str) -> Result<()> {
        let view = "am start -a android.intent.action.VIEW";
        let said = self
            .text(&format!("{view} -p {app} -d '{link}' 2>&1"))
            .await?;
        if said.contains("Error") {
            return Err(Error::Odd(said));
        }
        Ok(())
    }

    pub async fn has_store(&self) -> Result<bool> {
        let said = self.text("pm path com.android.vending").await?;
        Ok(said.starts_with("package:"))
    }
}

fn odd(e: impl std::fmt::Display) -> Error {
    Error::Odd(format!("That file can't be used: {e}"))
}

/// The APKs in a file. An archive's are put into a folder.
fn unpack(file: &Path, folder: &Path) -> Result<Vec<PathBuf>> {
    let mut archive = ZipArchive::new(File::open(file)?).map_err(odd)?;
    if archive.index_for_name(MANIFEST).is_some() {
        return Ok(vec![file.into()]);
    }
    let (mut out, mut size) = (Vec::new(), 0);
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(odd)?;
        let name = entry.enclosed_name();
        let name = name.as_ref().and_then(|name| name.file_name());
        let Some(name) = name.filter(|name| name.to_string_lossy().ends_with(".apk")) else {
            continue;
        };
        let to = folder.join(name);
        let mut part = File::create(&to)?;
        size += std::io::copy(&mut (&mut entry).take(MOST - size), &mut part)?;
        if size == MOST {
            return Err(odd("it's too large"));
        }
        out.push(to);
    }
    if out.is_empty() {
        return Err(odd("there's no app in it"));
    }
    Ok(out)
}

/// Without the parts for other processors, if there's one for this. Emulators can often run
/// others, too.
fn parts(all: Vec<PathBuf>, abis: &[&str]) -> Vec<PathBuf> {
    const ABIS: [&str; 4] = ["arm64_v8a", "armeabi_v7a", "x86_64", "x86"];
    let of = |part: &Path| {
        let name = part.file_stem()?.to_string_lossy().replace('-', "_");
        ABIS.into_iter()
            .find(|abi| name.ends_with(&format!(".{abi}")))
    };
    let own = |abi: &str| abis.iter().any(|own| own.replace('-', "_") == abi);
    let fits = all.iter().filter_map(|part| of(part)).any(own);
    let keep = |part: &PathBuf| !fits || of(part).is_none_or(own);
    all.into_iter().filter(keep).collect()
}

/// Whether everyone who signed an APK is the one who has to.
fn is_signed(apk: &Path, signer: Signer) -> Result<bool> {
    let block = signing_block(&mut File::open(apk)?)?;
    let certificates = block.as_deref().and_then(certificates).unwrap_or_default();
    let same = |one: &&[u8]| Sha256::digest(one).as_slice() == signer;
    Ok(!certificates.is_empty() && certificates.iter().all(|one| same(&one.as_slice())))
}

/// What's in front of a zip's list of files, if the APK is signed there.
fn signing_block(file: &mut File) -> Result<Option<Vec<u8>>> {
    let size = file.seek(SeekFrom::End(0))?;
    let tail = size.min((END_SIZE + COMMENT) as u64);
    file.seek(SeekFrom::Start(size - tail))?;
    let mut end = Vec::new();
    file.read_to_end(&mut end)?;
    // The comment after it reaches exactly to the file's end.
    let is_end = |at: &usize| {
        let rest = &end[*at..];
        rest.starts_with(&END)
            && usize::from(u16::from_le_bytes([rest[20], rest[21]])) == rest.len() - END_SIZE
    };
    let last = end.len().checked_sub(END_SIZE);
    let Some(at) = last.and_then(|last| (0..=last).rev().find(is_end)) else {
        return Ok(None);
    };
    let list = u64::from(number(&end[at + 16..]).unwrap_or(0));
    let Some(foot) = list.checked_sub(24) else {
        return Ok(None);
    };
    file.seek(SeekFrom::Start(foot))?;
    let mut head = [0; 24];
    file.read_exact(&mut head)?;
    let length = u64::from_le_bytes(head[..8].try_into().unwrap_or_default());
    if head[8..] != *MAGIC || length < 24 || length > list.min(64 << 20) {
        return Ok(None);
    }
    file.seek(SeekFrom::Start(list - length))?;
    let mut block = vec![0; length as usize - 24];
    file.read_exact(&mut block)?;
    Ok(Some(block))
}

fn number(bytes: &[u8]) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?))
}

/// Takes what has its length in front.
fn take<'a>(bytes: &mut &'a [u8]) -> Option<&'a [u8]> {
    let length = number(bytes)? as usize;
    let part = bytes.get(4..4 + length)?;
    *bytes = &bytes[4 + length..];
    Some(part)
}

/// The certificate of everyone who signed, in all schemes. `None` if something is odd.
fn certificates(mut block: &[u8]) -> Option<Vec<Vec<u8>>> {
    let mut out = Vec::new();
    while !block.is_empty() {
        let length = u64::from_le_bytes(block.get(..8)?.try_into().ok()?);
        let length = usize::try_from(length).ok()?;
        let pair = block.get(8..length.checked_add(8)?)?;
        block = &block[8 + length..];
        if !SCHEMES.contains(&number(pair)?) {
            continue;
        }
        let mut signers = take(&mut pair.get(4..)?)?;
        while !signers.is_empty() {
            let mut signed = take(&mut take(&mut signers)?)?;
            let _digests = take(&mut signed)?;
            out.push(take(&mut take(&mut signed)?)?.to_vec());
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn long(part: &[u8]) -> Vec<u8> {
        [&(part.len() as u32).to_le_bytes()[..], part].concat()
    }

    fn pair(id: u32, signers: &[&[u8]]) -> Vec<u8> {
        let signer = |certificate: &&[u8]| {
            let signed = [long(b"digests"), long(&long(certificate))].concat();
            long(&[long(&signed), long(b"signature")].concat())
        };
        let all: Vec<u8> = signers.iter().flat_map(signer).collect();
        let value = [&id.to_le_bytes()[..], &long(&all)].concat();
        [&(value.len() as u64).to_le_bytes()[..], &value].concat()
    }

    #[test]
    fn everyone_who_signed_counts() {
        let two = pair(SCHEMES[0], &[b"maker"]);
        let three = pair(SCHEMES[1], &[b"maker", b"someone"]);
        let other = pair(0x4272_6577, &[b"padding"]);
        let read = |block: &[u8]| certificates(block);
        let names = |all: &[&[u8]]| Some(all.iter().map(|one| one.to_vec()).collect::<Vec<_>>());
        assert_eq!(read(&[two.clone(), other].concat()), names(&[b"maker"]));
        let both = [two.clone(), three].concat();
        assert_eq!(read(&both), names(&[b"maker", b"maker", b"someone"]));
        assert_eq!(read(&two[..two.len() - 1]), None);
        assert_eq!(read(&[]), names(&[]));
    }

    #[test]
    fn only_this_processors_parts() {
        let all = [
            "base.apk",
            "config.arm64_v8a.apk",
            "split_config.x86_64.apk",
        ];
        let all = || all.map(PathBuf::from).to_vec();
        let left = |abis: &[&str]| parts(all(), abis).len();
        assert_eq!(left(&["arm64-v8a", "armeabi-v7a"]), 2);
        assert_eq!(left(&["x86_64", "arm64-v8a"]), 3);
        assert_eq!(left(&["riscv64"]), 3);
    }

    /// The game's real file, which isn't in the repository.
    #[test]
    fn knows_the_real_signature() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/xapk");
        let file = folder.join("config.en.apk");
        if !file.exists() {
            eprintln!("skipped: no {}", file.display());
            return;
        }
        let block = signing_block(&mut File::open(&file).unwrap()).unwrap();
        let all = certificates(&block.unwrap()).unwrap();
        let signer: Signer = Sha256::digest(&all[0]).into();
        assert_eq!(signer[..4], [0x9e, 0xa1, 0x46, 0xd9]);
        assert!(is_signed(&file, signer).unwrap());
        assert!(!is_signed(&file, [0; 32]).unwrap());
    }
}
