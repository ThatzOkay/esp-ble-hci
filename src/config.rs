use esp_hal::{Blocking, flash::Flash};

use crate::save::{Handle, Save};

const MAGIC: u32 = 0x4843_4901;

const SAVE_SIZE: usize = 5;
#[derive(Default)]
struct DebugConfig {
    enable: bool
}

struct Settings {
    debug: DebugConfig,
    baud_rate: u32
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            debug: DebugConfig::default(),
            baud_rate: 115_200,
        }
    }
}

impl Settings {
    fn encode(&self) -> [u8; SAVE_SIZE] {
        let [a, b, c, d] = self.baud_rate.to_le_bytes();
        [u8::from(self.debug.enable), a, b, c, d]
    }

    fn decode(data: &[u8]) -> Self {
        Self {
            debug: DebugConfig { enable: data[0] != 0 },
            baud_rate: u32::from_le_bytes([data[1], data[2], data[3], data[4]]),
        }
    }
}

pub struct Config {
    settings: Settings,
    save: Save,
    pub handle: Handle
}

impl Config {
    pub fn config_init(flash: Flash<'static, Blocking>) -> Self {
        let mut save = Save::new(flash, MAGIC);
        let handle = save
            .alloc(&Settings::default().encode(), |_| {})
            .expect("config fits in a save page");
        save.init();

        let settings = Settings::decode(save.data(handle));

        Self { settings, save, handle }
    }

    pub fn baud_rate(&self) -> u32 {
        self.settings.baud_rate
    }

    pub fn config_changed(&mut self) {
        let data = self.settings.encode();
        self.save.data_mut(self.handle).copy_from_slice(&data);
        self.save.request(false);
    }

    pub fn config_factory_reset(&mut self) {
        self.settings = Settings::default();
        self.config_changed();
    }

    pub fn config_poll(&mut self) {
        self.save.poll();
    }

    pub fn set_bauderate(&mut self, baud: u32) {
        self.settings.baud_rate = baud;
        self.config_changed();
    }
}
