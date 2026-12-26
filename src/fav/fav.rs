use std::io::{Read, Seek, Write};

use super::*;
use crate::gocompat::error::{Error, Result};
use crate::pttbbs::ptt::fav::{FAVT_BOARD, FAVT_FOLDER, FAVT_LINE, FavT, Favh, Fid, Lid};
use crate::pttbbs::ptttype::{BTLEN, Bid, ERR_INVALID_BID};
use crate::pttbbs::types::{bin_read, bin_write, cstr_to_bytes, read_full};
use crate::types::{big5_to_utf8, utf8_to_big5};

/// What the pointers `Root` and `Parent` of the Go type tell.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Link {
    /// Neither is set. Adding to such a folder panics.
    #[default]
    None,
    /// The folder is its own root and has no parent. Its number of favorites is checked against
    /// the limit, and is not counted in the folder that contains it.
    Root,
    /// The parent is the folder that contains it, and the root is the one of the parent.
    Parent,
}

/// The content of a folder. Change it through [`Fav::root`] or [`Fav::locate_fav`], which also
/// update the folders around it.
///
/// It has its own serialize method and does not directly copy by struct.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fav {
    pub fav_num: isize,
    pub depth: isize,

    pub link: Link,

    /// Number of the boards.
    pub n_boards: i16,
    /// Number of the lines.
    pub n_lines: i8,
    /// Number of the folders.
    pub n_folders: i8,
    /// Current max line id.
    pub line_id: Lid,
    /// Current max folder id.
    pub folder_id: Fid,

    pub favh: Vec<FavType>,
}

impl Fav {
    /// `NewFav(nil, nil, depth)`.
    pub fn new(depth: isize) -> Result<Self> {
        Self::with_link(Link::Root, depth)
    }

    /// `NewFav(parent, parent.Root, parent.Depth+1)`. The caller puts it into the parent.
    pub(super) fn new_child(parent: &Fav) -> Result<Self> {
        Self::with_link(Link::Parent, parent.depth + 1)
    }

    fn with_link(link: Link, depth: isize) -> Result<Self> {
        if depth >= FAV_MAXDEPTH {
            return Err(ERR_TOO_MUCH_DEPTH);
        }
        Ok(Fav {
            link,
            depth,
            ..Default::default()
        })
    }

    fn get_data_number(&self) -> usize {
        // Each number is at least 0 after reading.
        (self.n_boards as isize + self.n_lines as isize + self.n_folders as isize) as usize
    }

    pub fn write_favrec(&self, file: &mut impl Write) -> Result<()> {
        if self.depth == 0 {
            write(file, &FAV_VERSION.to_le_bytes())?;
        }

        write(file, &self.n_boards.to_le_bytes())?;
        write(file, &self.n_lines.to_le_bytes())?;
        write(file, &self.n_folders.to_le_bytes())?;

        let favh = &self.favh[..self.get_data_number()];
        for ft in favh {
            write(file, &ft.the_type.0.to_le_bytes())?;
            write(file, &ft.attr.0.to_le_bytes())?;

            // The casts create a missing record, which must not change what is written.
            let mut ft = ft.clone_record();
            let size = ft.the_type.get_type_size();
            match ft.the_type {
                FAVT_FOLDER => {
                    let folder = ft.cast_folder().ok_or(ERR_INVALID_FAV_FOLDER)?;
                    write(file, &folder.fid.0.to_le_bytes())?;
                    let mut title = [0; BTLEN + 1];
                    let text = utf8_to_big5(&folder.title);
                    let length = text.len().min(title.len());
                    title[..length].copy_from_slice(&text[..length]);
                    write(file, &title)?;
                }
                FAVT_BOARD => {
                    let board = ft.cast_board().ok_or(ERR_INVALID_FAV_BOARD)?;
                    let mut fields = Vec::with_capacity(size);
                    fields.extend(board.bid.0.to_le_bytes());
                    fields.extend(board.last_visit.to_le_bytes());
                    fields.extend(board.attr.0.to_le_bytes());
                    bin_write(file, &fields, size)?;
                }
                FAVT_LINE => {
                    let line = ft.cast_line().ok_or(ERR_INVALID_FAV_LINE)?;
                    bin_write(file, &line.lid.0.to_le_bytes(), size)?;
                }
                _ => {}
            }
        }

        for ft in favh {
            if ft.the_type != FAVT_FOLDER {
                continue;
            }
            match &ft.fp {
                Fp::Nil => {}
                Fp::Folder(folder) => {
                    if let Some(this_folder) = &folder.this_folder {
                        this_folder.write_favrec(file)?;
                    }
                }
                _ => return Err(ERR_INVALID_FAV_FOLDER),
            }
        }

        Ok(())
    }

    /// `ReadFavrec(file, nil, nil, 0)`.
    ///
    /// The caller has to read the version before, and to call `set_fav_type_fav_idx(0)` after.
    pub fn read_favrec(file: &mut (impl Read + Seek)) -> Result<Self> {
        Self::new(0)?.read(file)
    }

    /// <https://github.com/ptt/pttbbs/blob/master/mbbsd/fav.c>
    fn read(mut self, file: &mut (impl Read + Seek)) -> Result<Self> {
        let invalid = |_| ERR_INVALID_FAV_RECORD;
        self.n_boards = i16::from_le_bytes(read_full(file).map_err(invalid)?);
        self.n_lines = i8::from_le_bytes(read_full(file).map_err(invalid)?);
        self.n_folders = i8::from_le_bytes(read_full(file).map_err(invalid)?);
        if self.n_boards < 0 || self.n_lines < 0 || self.n_folders < 0 {
            return Err(ERR_INVALID_FAV_RECORD);
        }

        for _ in 0..self.get_data_number() {
            self.favh.push(read_fav_type(file)?);
        }
        self.fav_num = self.favh.len() as isize;

        for i in 0..self.favh.len() {
            match self.favh[i].the_type {
                FAVT_FOLDER => {
                    let this_folder = Self::new_child(&self)
                        .and_then(|child| child.read(file))
                        .map_err(|_| ERR_INVALID_FAV_FOLDER)?;
                    self.fav_num += this_folder.fav_num;
                    self.folder_id.0 = self.folder_id.0.wrapping_add(1);

                    let fid = self.folder_id;
                    let folder = self.favh[i].cast_folder().ok_or(ERR_INVALID_FAV_FOLDER)?;
                    folder.this_folder = Some(Box::new(this_folder));
                    folder.fid = fid;
                }
                FAVT_LINE => {
                    self.line_id.0 = self.line_id.0.wrapping_add(1);

                    let lid = self.line_id;
                    let line = self.favh[i].cast_line().ok_or(ERR_INVALID_FAV_LINE)?;
                    line.lid = lid;
                }
                _ => {}
            }
        }

        Ok(self)
    }

    /// The position and the favorite of a board, or `None` when it is not in this folder.
    pub fn get_board(&self, bid: Bid) -> Result<Option<(usize, &FavType)>> {
        if !bid.is_valid() {
            return Err(ERR_INVALID_BID);
        }
        Ok(self.get_fav_item(bid.0 as isize, FAVT_BOARD))
    }

    pub fn get_fav_item(&self, the_id: isize, the_type: FavT) -> Option<(usize, &FavType)> {
        self.favh
            .iter()
            .enumerate()
            .find(|(_, each)| each.the_type == the_type && each.get_id() == the_id)
    }

    pub fn clean_parent_and_root(&mut self) {
        self.link = Link::None;
        for folder in self.sub_folders() {
            folder.clean_parent_and_root();
        }
    }

    /// Numbers the favorites of this folder, then the ones of its folders. Returns the next number.
    pub fn set_fav_type_fav_idx(&mut self, start_fav_idx: isize) -> isize {
        for (idx, each) in self.favh.iter_mut().enumerate() {
            each.fav_idx = start_fav_idx + idx as isize;
        }
        let mut new_fav_idx = start_fav_idx + self.favh.len() as isize;
        for folder in self.sub_folders() {
            new_fav_idx = folder.set_fav_type_fav_idx(new_fav_idx);
        }
        new_fav_idx
    }

    fn sub_folders(&mut self) -> impl Iterator<Item = &mut Fav> {
        self.favh
            .iter_mut()
            .filter(|each| each.the_type == FAVT_FOLDER)
            .filter_map(|each| each.cast_folder()?.this_folder.as_deref_mut())
    }
}

impl FavType {
    /// A copy without the content of the folder, which can be large.
    fn clone_record(&self) -> FavType {
        let fp = match &self.fp {
            Fp::Folder(folder) => Fp::Folder(FavFolder {
                fid: folder.fid,
                title: folder.title.clone(),
                this_folder: None,
            }),
            fp => fp.clone(),
        };
        FavType { fp, ..*self }
    }
}

fn write(file: &mut impl Write, data: &[u8]) -> Result<()> {
    file.write_all(data).map_err(Error::from_display)
}

fn read_fav_type(file: &mut (impl Read + Seek)) -> Result<FavType> {
    let read_i8 = |file: &mut _, error: Error| {
        let byte = read_full(file).map_err(|_| error)?;
        Ok(i8::from_le_bytes(byte))
    };

    let the_type = FavT(read_i8(file, ERR_INVALID_FAV_TYPE)?);
    if !the_type.is_valid_fav_type() {
        return Err(ERR_INVALID_FAV_TYPE);
    }
    let attr = Favh(read_i8(file, ERR_INVALID_FAV_TYPE)?);

    let size = the_type.get_type_size();
    let fp = match the_type {
        FAVT_FOLDER => {
            let fid = Fid(read_i8(file, ERR_INVALID_FAV_FOLDER)?);
            let title: [u8; BTLEN + 1] = read_full(file).map_err(|_| ERR_INVALID_FAV_FOLDER)?;
            Fp::Folder(FavFolder {
                fid,
                title: big5_to_utf8(cstr_to_bytes(&title)),
                this_folder: None,
            })
        }
        FAVT_BOARD => {
            let [b0, b1, b2, b3, v0, v1, v2, v3, attr] =
                bin_read(file, size).map_err(|_| ERR_INVALID_FAV_BOARD)?;
            Fp::Board(FavBoard {
                bid: Bid(i32::from_le_bytes([b0, b1, b2, b3])),
                last_visit: i32::from_le_bytes([v0, v1, v2, v3]),
                attr: Favh(attr as i8),
            })
        }
        _ => {
            let [lid] = bin_read(file, size).map_err(|_| ERR_INVALID_FAV_LINE)?;
            Fp::Line(FavLine {
                lid: Lid(lid as i8),
            })
        }
    };
    Ok(FavType {
        fav_idx: 0,
        the_type,
        attr,
        fp,
    })
}
