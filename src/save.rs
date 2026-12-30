use esp_hal::{
    Blocking, efuse,
    flash::{Error, Flash},
    time::{Duration, Instant},
};
use esp_println::println;

const SECTOR_SIZE: u32 = 4096;
const PAGE_SIZE: usize = 256;
const PAGES: u32 = SECTOR_SIZE / PAGE_SIZE as u32;
/// Flash size written in the image header (`scripts/package.sh`). The ROM refuses to write past
/// it, even on a bigger flash chip.
const HEADER_FLASH_SIZE: usize = 0x40_0000;

const DATA_SIZE: usize = PAGE_SIZE - 4;
const MAX_MODULES: usize = 8;
const SAVE_TIMEOUT: Duration = Duration::from_secs(5);

type Words = [u32; PAGE_SIZE / 4];

#[derive(Clone, Copy, PartialEq)]
struct Page {
    magic: u32,
    data: [u8; DATA_SIZE],
}

impl Page {
    const EMPTY: Self = Page {
        magic: 0,
        data: [0; DATA_SIZE],
    };

    fn from_words(words: &Words) -> Self {
        let mut page = Page::EMPTY;
        page.magic = words[0];
        for (bytes, word) in page.data.chunks_exact_mut(4).zip(&words[1..]) {
            bytes.copy_from_slice(&word.to_le_bytes());
        }
        page
    }

    fn to_words(self) -> Words {
        let mut words = [0; PAGE_SIZE / 4];
        words[0] = self.magic;
        for (word, bytes) in words[1..].iter_mut().zip(self.data.chunks_exact(4)) {
            *word = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        }
        words
    }
}

#[derive(Clone, Copy)]
struct Module {
    offset: usize,
    size: usize,
    after_load: fn(&[u8]),
}

#[derive(Clone, Copy)]
pub struct Handle {
    offset: usize,
    size: usize,
}

pub struct Save {
    flash: Flash<'static, Blocking>,
    /// The last sector of the flash that we can write.
    sector_offset: u32,
    magic: u32,
    modules: [Option<Module>; MAX_MODULES],
    module_num: usize,
    used: usize,
    old_data: Page,
    new_data: Page,
    default_data: Page,
    data_page: Option<u32>,
    requested_at: Option<Instant>,
}

impl Save {
    pub fn new(flash: Flash<'static, Blocking>, magic: u32) -> Self {
        let sector_offset = flash.capacity().min(HEADER_FLASH_SIZE) as u32 - SECTOR_SIZE;
        Save {
            flash,
            sector_offset,
            magic,
            modules: [None; MAX_MODULES],
            module_num: 0,
            used: 0,
            old_data: Page::EMPTY,
            new_data: Page::EMPTY,
            default_data: Page::EMPTY,
            data_page: None,
            requested_at: None,
        }
    }

    pub fn alloc(&mut self, default: &[u8], after_load: fn(&[u8])) -> Option<Handle> {
        let offset = self.used;
        let size = default.len();
        if self.module_num >= MAX_MODULES || size > DATA_SIZE - offset {
            return None;
        }

        self.modules[self.module_num] = Some(Module {
            offset,
            size,
            after_load,
        });
        self.module_num += 1;
        self.used += size;
        self.default_data.data[offset..offset + size].copy_from_slice(default);

        Some(Handle { offset, size })
    }

    pub fn data(&self, handle: Handle) -> &[u8] {
        &self.new_data.data[handle.offset..handle.offset + handle.size]
    }

    pub fn data_mut(&mut self, handle: Handle) -> &mut [u8] {
        &mut self.new_data.data[handle.offset..handle.offset + handle.size]
    }

    pub fn init(&mut self) {
        self.load();
        self.poll();
        self.loaded();
    }

    pub fn poll(&mut self) {
        if self
            .requested_at
            .is_some_and(|at| at.elapsed() > SAVE_TIMEOUT)
        {
            self.flush();
        }
    }

    pub fn request(&mut self, immediately: bool) {
        if self.requested_at.is_none() {
            println!("Save requested.");
            self.new_data.magic = self.magic;
            self.requested_at = Some(Instant::now());
        }
        if immediately {
            self.flush();
        }
    }

    fn flush(&mut self) {
        self.requested_at = None;
        if self.old_data == self.new_data {
            return;
        }
        if let Err(e) = self.program() {
            println!("Program Flash Failed: {e:?}");
        }
    }

    fn program(&mut self) -> Result<(), Error> {
        let page = self.data_page.take().map_or(0, |i| (i + 1) % PAGES);
        //println!("Program Flash {page} {:8x}", self.new_data.magic);

        let words = self.new_data.to_words();
        unsafe {
            if page == 0 {
                self.flash
                    .erase(self.sector_offset, self.sector_offset + SECTOR_SIZE)?;
            }
            self.flash.write(self.page_offset(page), &words)?;
        }

        self.data_page = Some(page);
        self.old_data = self.new_data;
        Ok(())
    }

    fn page_offset(&self, page: u32) -> u32 {
        self.sector_offset + page * PAGE_SIZE as u32
    }

    fn load_default(&mut self) {
        println!("Load Default");
        self.new_data = self.default_data;
        self.new_data.magic = self.magic;
    }

    fn find_newest(&mut self) -> Result<Option<(u32, Page)>, Error> {
        let mut newest = None;
        for i in 0..PAGES {
            let mut words = [0; PAGE_SIZE / 4];
            self.flash.read(self.page_offset(i), &mut words)?;
            if words[0] != self.magic {
                break;
            }
            newest = Some((i, Page::from_words(&words)));
        }
        Ok(newest)
    }

    fn load(&mut self) {
        let newest = self.find_newest().unwrap_or_else(|e| {
            println!("Read Flash Failed: {e:?}");
            None
        });

        let Some((page, data)) = newest else {
            self.load_default();
            self.request(false);
            return;
        };

        self.data_page = Some(page);
        self.old_data = data;
        self.new_data = data;
        println!("Page Loaded {page} {:8x}", data.magic);
    }

    fn loaded(&self) {
        for module in self.modules.iter().flatten() {
            (module.after_load)(&self.new_data.data[module.offset..module.offset + module.size]);
        }
    }
}

pub fn board_id_64() -> u64 {
    efuse::base_mac_address()
        .as_bytes()
        .iter()
        .fold(0, |id, &byte| (id << 8) | u64::from(byte))
}

pub fn board_id_32() -> u32 {
    let id = board_id_64();
    (id >> 32) as u32 ^ id as u32
}
