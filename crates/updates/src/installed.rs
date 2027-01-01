//! How this StarVizion was installed, and how a new one takes its place.

use std::env;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::UpdateError;

/// What the setup for Windows puts beside the program.
const UNINSTALLER: &str = "unins000.exe";

/// A StarVizion that can be replaced. One somebody built for themselves is none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Installed {
    /// The one file it runs from.
    AppImage(PathBuf),
    /// Installed by the setup for Windows, which is downloaded into this folder.
    Setup { downloads: PathBuf },
}

/// What is left to do once the new version is in place.
#[derive(Debug)]
pub enum Next {
    /// End StarVizion, then run this.
    EndAndRun(Box<Command>),
    /// End StarVizion: the setup waits for that, and starts the new one.
    End,
}

impl Installed {
    /// How the StarVizion that runs was installed; `None` for one that cannot be replaced. A setup would be downloaded
    /// into `downloads`, a folder used for nothing else.
    pub fn find(downloads: PathBuf) -> Option<Installed> {
        let program = env::current_exe().ok()?;
        let app_image = (env::var_os("APPIMAGE"), env::var_os("APPDIR"));
        Installed::of(&program, app_image, downloads)
    }

    fn of(
        program: &Path,
        (app_image, opened_in): (Option<OsString>, Option<OsString>),
        downloads: PathBuf,
    ) -> Option<Installed> {
        let folder = program.parent()?;
        if folder.join(UNINSTALLER).is_file() {
            return Some(Installed::Setup { downloads });
        }
        // WHY: a program started from another AppImage, such as an editor or a terminal, has that one's variables. Only
        // where the AppImage is opened tells that it is StarVizion's, and nothing else may be replaced.
        let opened_in = fs::canonicalize(opened_in?).ok()?;
        if !fs::canonicalize(program).ok()?.starts_with(opened_in) {
            return None;
        }
        // WHY: the file itself, so that a link to it stays a link.
        let file = fs::canonicalize(app_image?).ok()?;
        Some(Installed::AppImage(file))
    }

    /// The name of its file in a release.
    pub fn file_name(&self) -> &'static str {
        match self {
            Installed::AppImage(_) => "StarVizion-x86_64.AppImage",
            Installed::Setup { .. } => "StarVizion-Setup.exe",
        }
    }

    /// Where the new version is downloaded to. Its folder is made if it is not there.
    ///
    /// # Errors
    ///
    /// If nothing can be written there, so this StarVizion cannot be replaced.
    pub fn place_for_download(&self) -> Result<PathBuf, UpdateError> {
        let place = self.download();
        let failed = |error| UpdateError::NotWritten {
            path: place.clone(),
            error,
        };
        if let Installed::Setup { downloads } = self {
            fs::create_dir_all(downloads).map_err(failed)?;
        }
        File::create(&place).map_err(failed)?;
        fs::remove_file(&place).map_err(failed)?;
        Ok(place)
    }

    /// Removes what an update left behind: one that was stopped, or the setup of one that worked.
    ///
    /// # Errors
    ///
    /// If it is there and cannot be removed.
    pub fn tidy(&self) -> io::Result<()> {
        let removed = match self {
            Installed::AppImage(_) => fs::remove_file(self.download()),
            Installed::Setup { downloads } => fs::remove_dir_all(downloads),
        };
        match removed {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    /// Puts the version downloaded and checked in place of this one. `data_folder` is the one this StarVizion was
    /// started with, if it was named; the new one is started with it too.
    ///
    /// # Errors
    ///
    /// If that did not work. This StarVizion is as it was then.
    pub fn put_in_place(&self, data_folder: Option<&Path>) -> Result<Next, UpdateError> {
        let new = self.download();
        match self {
            Installed::AppImage(file) => {
                replace(file, &new).map_err(|error| UpdateError::NotWritten {
                    path: file.clone(),
                    error,
                })?;
                let mut command = Command::new(file);
                if let Some(folder) = data_folder {
                    command.arg("--data-folder").arg(folder);
                }
                Ok(Next::EndAndRun(Box::new(command)))
            }
            Installed::Setup { .. } => {
                Command::new(new)
                    .args(setup_arguments(std::process::id(), data_folder))
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .map_err(UpdateError::SetupNotStarted)?;
                Ok(Next::End)
            }
        }
    }

    fn download(&self) -> PathBuf {
        match self {
            // WHY: beside the old one, so that putting it in place is a rename, which happens whole or not at all.
            Installed::AppImage(file) => {
                let mut name = OsString::from(".");
                name.push(file.file_name().unwrap_or_default());
                name.push(".new");
                file.with_file_name(name)
            }
            Installed::Setup { downloads } => downloads.join(self.file_name()),
        }
    }
}

/// Puts the AppImage `new` in place of `old`, which goes on running: Linux keeps its file until it ends.
fn replace(old: &Path, new: &Path) -> io::Result<()> {
    // WHY: who may run it stays as the user set it.
    fs::set_permissions(new, fs::metadata(old)?.permissions())?;
    fs::rename(new, old)
}

/// What `packaging/starvizion.iss` is started with. It waits for the program numbered `waits_for` to end.
fn setup_arguments(waits_for: u32, data_folder: Option<&Path>) -> Vec<OsString> {
    let mut arguments = vec!["/SILENT".into(), format!("/WAITFOR={waits_for}").into()];
    if let Some(folder) = data_folder {
        let mut argument = OsString::from("/DATAFOLDER=");
        argument.push(folder);
        arguments.push(argument);
    }
    arguments
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own, removed when the test ends.
    struct Folder(PathBuf);

    impl Folder {
        fn new(test: &str) -> Folder {
            let name = format!("starvizion-updates-{test}-{}", std::process::id());
            let path = env::temp_dir().join(name);
            // WHY: a folder left by an earlier run that was stopped would make the test unreliable.
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Folder(fs::canonicalize(path).unwrap())
        }

        fn file(&self, name: &str) -> PathBuf {
            let path = self.0.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, name).unwrap();
            path
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            // WHY: cleaning up after a test; a leftover temp folder is harmless.
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn only_starvizions_own_appimage_and_an_installed_one_can_be_replaced() {
        let folder = Folder::new("find");
        let (image, mount) = (folder.file("Star.AppImage"), folder.0.join("mount"));
        let inside = folder.file("mount/usr/bin/starvizion");
        let built = folder.file("target/debug/starvizion");
        let variables = || (Some(image.clone().into()), Some(mount.clone().into()));
        let of = |program: &Path, variables| Installed::of(program, variables, "updates".into());

        let app_image = Installed::AppImage(image.clone());
        assert_eq!(of(&inside, variables()), Some(app_image));
        // Built by hand in a terminal that is an AppImage itself.
        assert_eq!(of(&built, variables()), None);
        assert_eq!(of(&built, (None, None)), None);

        let installed = folder.file("Programs/starvizion.exe");
        folder.file("Programs/unins000.exe");
        let setup = Installed::Setup {
            downloads: "updates".into(),
        };
        assert_eq!(of(&installed, (None, None)), Some(setup));
    }

    #[cfg(unix)]
    #[test]
    fn a_new_appimage_takes_the_place_and_the_permissions_of_the_old_one() {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new("replace");
        let old = folder.file("My StarVizion.AppImage");
        fs::set_permissions(&old, fs::Permissions::from_mode(0o744)).unwrap();
        let installed = Installed::AppImage(old.clone());
        fs::write(installed.place_for_download().unwrap(), "new").unwrap();

        let next = installed.put_in_place(Some(Path::new("/my data"))).unwrap();

        assert_eq!(fs::read_to_string(&old).unwrap(), "new");
        let mode = fs::metadata(&old).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o744);
        assert_eq!(fs::read_dir(&folder.0).unwrap().count(), 1);
        let Next::EndAndRun(command) = next else {
            panic!("an AppImage is started again by StarVizion itself");
        };
        assert_eq!(command.get_program(), old.as_os_str());
        assert!(command.get_args().eq(["--data-folder", "/my data"]));
    }

    #[test]
    fn a_folder_that_is_not_there_cannot_take_a_download() {
        let folder = Folder::new("nowhere");
        let installed = Installed::AppImage(folder.0.join("gone/Star.AppImage"));
        let error = installed.place_for_download().unwrap_err();
        assert!(matches!(error, UpdateError::NotWritten { .. }), "{error}");
        installed.tidy().unwrap();
    }

    #[test]
    fn what_an_update_left_behind_is_removed_and_nothing_else() {
        let folder = Folder::new("tidy");
        let installed = Installed::AppImage(folder.file("Star.AppImage"));
        folder.file(".Star.AppImage.new");
        installed.tidy().unwrap();
        assert_eq!(fs::read_dir(&folder.0).unwrap().count(), 1);
        installed.tidy().unwrap();
    }

    #[test]
    fn the_setup_gets_what_to_wait_for_and_the_data_folder() {
        assert_eq!(setup_arguments(7, None), ["/SILENT", "/WAITFOR=7"]);
        let named = setup_arguments(7, Some(Path::new("C:\\my data")));
        assert_eq!(named.last().unwrap(), "/DATAFOLDER=C:\\my data");
    }
}
