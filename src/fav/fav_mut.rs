use super::*;
use crate::gocompat::error::{Error, Result};
use crate::gocompat::strconv::atoi;
use crate::pttbbs::ptt::fav::{FAVH_FAV, FAVT_BOARD, FAVT_FOLDER, FAVT_LINE, FavT};
use crate::pttbbs::ptttype::Bid;

/// A folder in a tree that is being changed. Go reaches the folders around it through its
/// `Parent` and `Root` pointers.
pub struct FavMut<'a> {
    root: &'a mut Fav,
    /// The positions of the folders on the way from the root.
    path: Vec<usize>,
}

impl Fav {
    /// The folder itself, to change it. Use it for the outermost folder only.
    pub fn root(&mut self) -> FavMut<'_> {
        FavMut {
            root: self,
            path: Vec::new(),
        }
    }

    /// Locates a folder. The first level is this folder itself, so `[""]` is the root and
    /// `["", "2"]` is the folder at position 2 of the root.
    pub fn locate_fav(&mut self, level_idx_list: &[impl AsRef<str>]) -> Result<FavMut<'_>> {
        let mut located = self.root();
        for level_idx in level_idx_list.iter().skip(1) {
            let level_idx = level_idx.as_ref();
            let idx = if level_idx.is_empty() {
                0
            } else {
                atoi(level_idx).map_err(Error::from_display)?
            };
            let is_folder = |each: &FavType| each.the_type == FAVT_FOLDER;
            let idx = usize::try_from(idx).map_err(|_| ERR_INVALID_LEVEL_IDX)?;
            if !located.fav().favh.get(idx).is_some_and(is_folder) {
                return Err(ERR_INVALID_LEVEL_IDX);
            }
            located.path.push(idx);
        }
        Ok(located)
    }
}

impl FavMut<'_> {
    pub fn fav(&self) -> &Fav {
        self.at(self.path.len())
    }

    fn fav_mut(&mut self) -> &mut Fav {
        self.at_mut(self.path.len())
    }

    /// The folder after `levels` steps from the root.
    fn at(&self, levels: usize) -> &Fav {
        let mut fav = &*self.root;
        for idx in &self.path[..levels] {
            fav = match &fav.favh[*idx].fp {
                Fp::Folder(folder) => folder.this_folder.as_deref(),
                _ => None,
            }
            .expect("the favorite is a folder with content; Go dereferences it too");
        }
        fav
    }

    fn at_mut(&mut self, levels: usize) -> &mut Fav {
        let mut fav = &mut *self.root;
        for idx in &self.path[..levels] {
            fav = match &mut fav.favh[*idx].fp {
                Fp::Folder(folder) => folder.this_folder.as_deref_mut(),
                _ => None,
            }
            .expect("the favorite is a folder with content; Go dereferences it too");
        }
        fav
    }

    /// The number of steps to `Root`, the nearest folder that is its own root.
    fn root_level(&self) -> usize {
        let mut level = self.path.len();
        loop {
            match self.at(level).link {
                Link::Root => return level,
                Link::Parent if level > 0 => level -= 1,
                _ => panic!("the folder has no root; Go dereferences it too"),
            }
        }
    }

    fn is_max_size(&self) -> bool {
        self.at(self.root_level()).fav_num >= MAX_FAV
    }

    /// `IncreaseFavNum` and `DeleteFavNum`: the folder and its parents.
    fn change_fav_num(&mut self, difference: isize) {
        for level in (0..=self.path.len()).rev() {
            let fav = self.at_mut(level);
            fav.fav_num += difference;
            if fav.link != Link::Parent {
                break;
            }
        }
    }

    /// Returns the position of the board, which may be there already.
    pub fn add_board(&mut self, bid: Bid) -> Result<usize> {
        if let Some((idx, _)) = self.fav().get_board(bid)? {
            return Ok(idx);
        }

        if self.is_max_size() {
            return Err(ERR_TOO_MANY_FAVS);
        }

        let board = FavBoard {
            bid,
            ..Default::default()
        };
        Ok(self.pre_append(FAVT_BOARD, Fp::Board(board)))
    }

    /// Returns the position of the new line.
    pub fn add_line(&mut self) -> Result<usize> {
        if self.is_max_size() {
            return Err(ERR_TOO_MANY_FAVS);
        }

        if self.fav().n_lines >= MAX_LINE {
            return Err(ERR_TOO_MANY_LINES);
        }

        Ok(self.pre_append(FAVT_LINE, Fp::Line(FavLine::default())))
    }

    /// Returns the position of the new folder.
    pub fn add_folder(&mut self, title: &str) -> Result<usize> {
        if self.is_max_size() {
            return Err(ERR_TOO_MANY_FAVS);
        }

        if self.fav().n_folders >= MAX_FOLDER {
            return Err(ERR_TOO_MANY_FOLDERS);
        }

        let folder = FavFolder {
            title: title.to_string(),
            this_folder: Some(Box::new(Fav::new_child(self.fav())?)),
            ..Default::default()
        };
        Ok(self.pre_append(FAVT_FOLDER, Fp::Folder(folder)))
    }

    /// Although it is named like the function in
    /// <https://github.com/ptt/pttbbs/blob/master/mbbsd/fav.c#L804>, it appends to the end.
    fn pre_append(&mut self, the_type: FavT, mut fp: Fp) -> usize {
        let fav = self.fav_mut();
        match &mut fp {
            Fp::Board(_) => fav.n_boards = fav.n_boards.wrapping_add(1),
            Fp::Line(line) => {
                fav.n_lines += 1;
                fav.line_id.0 = fav.line_id.0.wrapping_add(1);
                line.lid = fav.line_id;
            }
            Fp::Folder(folder) => {
                fav.n_folders += 1;
                fav.folder_id.0 = fav.folder_id.0.wrapping_add(1);
                folder.fid = fav.folder_id;
            }
            Fp::Nil => {}
        }
        fav.favh.push(FavType {
            fav_idx: 0,
            the_type,
            attr: FAVH_FAV,
            fp,
        });
        let idx = fav.favh.len() - 1;
        self.change_fav_num(1);
        idx
    }

    pub fn delete_idx(&mut self, idx: isize) -> Result<()> {
        let fav = self.fav_mut();
        let idx = usize::try_from(idx).map_err(|_| ERR_INVALID_FAV_RECORD)?;
        if idx >= fav.favh.len() {
            return Err(ERR_INVALID_FAV_RECORD);
        }

        let mut fav_num = 1;
        let mut child = fav.favh.remove(idx);
        let later = &mut fav.favh[idx..];
        match child.the_type {
            FAVT_BOARD => fav.n_boards = fav.n_boards.wrapping_sub(1),
            FAVT_FOLDER => {
                fav.n_folders = fav.n_folders.wrapping_sub(1);
                fav_num += child
                    .cast_folder()
                    .and_then(|folder| folder.this_folder.as_ref())
                    .expect("the favorite is a folder with content; Go dereferences it too")
                    .fav_num;
                for each in later.iter_mut().filter(|e| e.the_type == FAVT_FOLDER) {
                    if let Some(folder) = each.cast_folder() {
                        folder.fid.0 = folder.fid.0.wrapping_sub(1);
                    }
                }
            }
            FAVT_LINE => {
                fav.n_lines = fav.n_lines.wrapping_sub(1);
                for each in later.iter_mut().filter(|e| e.the_type == FAVT_LINE) {
                    if let Some(line) = each.cast_line() {
                        line.lid.0 = line.lid.0.wrapping_sub(1);
                    }
                }
            }
            _ => {}
        }

        self.change_fav_num(-fav_num);
        Ok(())
    }
}
