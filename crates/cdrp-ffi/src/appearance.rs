//! How the app looks and what it says, before anything else is ready.

use std::sync::Arc;

use cdrp_domain::Platform;
use cdrp_presentation::{
    AndroidHints, Brand, FontFile, LogoShape, Look, Notice, People, Presenter, Words,
};
use zeroize::Zeroizing;

use crate::callbacks::{ForeignClock, ForeignFiles, PhoneClock, PhoneFiles};

/// The brand and the words. It exists before [`crate::CrossDeskCore`], so that the first picture
/// already has the right colours, and also when the core cannot start.
#[derive(Debug, uniffi::Object)]
pub struct Appearance {
    presenter: Arc<Presenter>,
}

impl Appearance {
    pub(crate) fn presenter(&self) -> Arc<Presenter> {
        Arc::clone(&self.presenter)
    }
}

#[uniffi::export]
impl Appearance {
    /// Reads the brand. With a broken brand file it is CrossDesk's own brand, and the reason is
    /// in the log.
    #[uniffi::constructor]
    pub fn new(files: Arc<dyn PhoneFiles>, clock: Arc<dyn PhoneClock>) -> Arc<Self> {
        let brand = Brand::load(&ForeignFiles(files)).unwrap_or_else(|error| {
            tracing::warn!(%error, "the brand is not used");
            Brand::default()
        });
        let clock = Arc::new(ForeignClock(clock));
        Arc::new(Self {
            presenter: Arc::new(Presenter::new(brand, Platform::current(), clock)),
        })
    }

    pub fn look(&self) -> Look {
        self.presenter.look()
    }

    pub fn words(&self) -> Words {
        self.presenter.words()
    }

    /// The parts of the logo, step by step. Empty if the brand has no logo. Its size is in
    /// `Look`.
    pub fn logo_shapes(&self) -> Vec<LogoShape> {
        match &self.presenter.brand().logo {
            Some(logo) => logo.shapes.clone(),
            None => Vec::new(),
        }
    }

    /// The fonts of the brand folder. A font of the brand that is not here belongs to the system.
    pub fn fonts(&self) -> Vec<FontFile> {
        self.presenter.brand().font_files.clone()
    }

    /// What to say if `CrossDeskCore` cannot be created.
    pub fn cannot_start(&self) -> String {
        cdrp_presentation::cannot_start(self.presenter.brand())
    }

    /// What is wrong with a new password, or nothing.
    pub fn password_problem(&self, password: String, repeated: String) -> Option<String> {
        let (password, repeated) = (Zeroizing::new(password), Zeroizing::new(repeated));
        cdrp_presentation::password_problem(&password, &repeated).map(str::to_owned)
    }

    /// The notice that stays as long as others can reach this phone.
    pub fn lasting_notice(&self, people: People) -> Notice {
        self.presenter.lasting_notice(&people)
    }

    pub fn stopped_by_android_notice(&self) -> Notice {
        self.presenter.stopped_by_android_notice()
    }

    /// Android wants a notice as long as the app works while its list of files is in front.
    pub fn choosing_files_notice(&self, device: String) -> Notice {
        self.presenter.choosing_files_notice(&device)
    }

    pub fn android_hints(&self) -> AndroidHints {
        self.presenter.android_hints()
    }

    /// What an iPhone says as long as iOS does not let the app look for devices on the network.
    /// `device` is "iPhone" or "iPad".
    pub fn network_refused_notice(&self, device: String) -> Notice {
        self.presenter.network_refused_notice(&device)
    }
}
