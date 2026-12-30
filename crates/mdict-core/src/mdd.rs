use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::error::{Error, Result};
use crate::mdict::Mdict;
use crate::util::normalize_resource_path;

const BLOCK_CACHE_COUNT: usize = 8;
const BLOCK_CACHE_BYTES: usize = 8 * 1024 * 1024;

struct BlockCache {
    map: HashMap<usize, Arc<Vec<u8>>>,
    order: VecDeque<usize>,
    total_bytes: usize,
}

impl BlockCache {
    fn new() -> Self {
        Self {
            map: HashMap::new(),
            order: VecDeque::new(),
            total_bytes: 0,
        }
    }

    fn get(&mut self, index: usize) -> Option<Arc<Vec<u8>>> {
        let block = self.map.get(&index)?.clone();
        self.order.retain(|&item| item != index);
        self.order.push_back(index);
        Some(block)
    }

    fn insert(&mut self, index: usize, block: Arc<Vec<u8>>) {
        let size = block.len();
        if size > BLOCK_CACHE_BYTES {
            return;
        }
        if let Some(old) = self.map.remove(&index) {
            self.total_bytes -= old.len();
            self.order.retain(|&item| item != index);
        }
        while !self.map.is_empty()
            && (self.map.len() >= BLOCK_CACHE_COUNT
                || self.total_bytes.saturating_add(size) > BLOCK_CACHE_BYTES)
        {
            let Some(old_index) = self.order.pop_front() else {
                break;
            };
            if let Some(old) = self.map.remove(&old_index) {
                self.total_bytes -= old.len();
            }
        }
        self.map.insert(index, block);
        self.order.push_back(index);
        self.total_bytes += size;
    }
}

/// Random-access reader for the resources of one MDD file.
pub struct MddReader {
    path: PathBuf,
    mdict: Mdict,
    map: HashMap<String, usize>,
    ends: Vec<u64>,
    block_cache: Mutex<BlockCache>,
}

impl MddReader {
    pub fn open(path: &Path) -> Result<Self> {
        let mdict = Mdict::open(path)?;
        if !mdict.is_mdd() {
            return Err(Error::format(format!(
                "{} is not an MDD file",
                path.display()
            )));
        }
        let entries = mdict.entries();
        let total = mdict.total_decompressed_size();
        let mut ends = vec![0u64; entries.len()];
        let mut map = HashMap::with_capacity(entries.len());
        for (index, entry) in entries.iter().enumerate() {
            let next = entries
                .get(index + 1)
                .map(|next| next.offset)
                .unwrap_or(total);
            let block_end = mdict.block_end_for(entry.offset)?;
            ends[index] = next.min(block_end).min(total);
            map.entry(normalize_resource_path(&entry.text))
                .or_insert(index);
        }
        Ok(Self {
            path: path.to_path_buf(),
            mdict,
            map,
            ends,
            block_cache: Mutex::new(BlockCache::new()),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn contains(&self, resource: &str) -> bool {
        self.map.contains_key(&normalize_resource_path(resource))
    }

    pub fn read(&self, resource: &str) -> Result<Option<Vec<u8>>> {
        let key = normalize_resource_path(resource);
        let Some(&index) = self.map.get(&key) else {
            return Ok(None);
        };
        let start = self.mdict.entries()[index].offset;
        let end = self.ends[index];
        if end <= start {
            return Ok(Some(Vec::new()));
        }
        Ok(Some(self.read_cached_range(start, end)?))
    }

    fn read_cached_range(&self, start: u64, end: u64) -> Result<Vec<u8>> {
        let total = self.mdict.total_decompressed_size();
        let end = end.min(total);
        if start >= end {
            return Ok(Vec::new());
        }
        let mut out = Vec::with_capacity((end - start).min(16 * 1024 * 1024) as usize);
        let mut cursor = start;
        while cursor < end {
            let (block_index, block_start, block_end) = self.mdict.block_bounds(cursor)?;
            if block_end <= cursor {
                return Err(Error::format("record block offset did not advance"));
            }
            let block = self.cached_block(block_index)?;
            let range_end = end.min(block_end);
            let slice_start = cursor.saturating_sub(block_start) as usize;
            let slice_end = (range_end.saturating_sub(block_start) as usize).min(block.len());
            if slice_start < slice_end {
                out.extend_from_slice(&block[slice_start..slice_end]);
            }
            cursor = range_end;
        }
        Ok(out)
    }

    fn cached_block(&self, index: usize) -> Result<Arc<Vec<u8>>> {
        if let Some(block) = self.block_cache.lock().unwrap().get(index) {
            return Ok(block);
        }
        let block = Arc::new(self.mdict.decompress_block(index)?);
        let mut cache = self.block_cache.lock().unwrap();
        if let Some(existing) = cache.get(index) {
            return Ok(existing);
        }
        cache.insert(index, block.clone());
        Ok(block)
    }
}

/// One or more split MDD files belonging to the same dictionary.
pub struct MddSet {
    readers: Vec<MddReader>,
}

impl MddSet {
    /// Open all MDD files in `paths`.  Files that fail to parse are skipped so
    /// one broken split file does not make every resource unavailable.
    pub fn open(paths: &[PathBuf]) -> Result<Self> {
        let mut readers = Vec::new();
        for path in paths {
            match MddReader::open(path) {
                Ok(reader) => readers.push(reader),
                Err(error) => log::warn!("skip MDD {}: {error}", path.display()),
            }
        }
        if readers.is_empty() {
            return Err(Error::NotFound("没有可用的 MDD 文件".to_string()));
        }
        Ok(Self { readers })
    }

    pub fn len(&self) -> usize {
        self.readers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.readers.is_empty()
    }

    pub fn read(&self, resource: &str) -> Result<Option<Vec<u8>>> {
        for reader in &self.readers {
            if let Some(bytes) = reader.read(resource)? {
                return Ok(Some(bytes));
            }
        }
        Ok(None)
    }
}
