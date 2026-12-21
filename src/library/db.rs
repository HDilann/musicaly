use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};

use crate::error::Result;

#[derive(Debug, Clone, PartialEq)]
pub struct TrackRecord {
    pub id: i64,
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub track_no: Option<u32>,
    pub year: Option<u32>,
    pub duration_secs: f64,
    pub codec: String,
    pub sample_rate: Option<u32>,
    pub bit_depth: Option<u32>,
    pub bitrate_kbps: Option<u32>,
    pub replay_gain_db: f32,
    pub favorite: bool,
    pub hidden: bool,
    pub date_added: i64,
}

impl TrackRecord {
    pub fn display_title(&self) -> &str {
        if self.title.is_empty() {
            self.path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Unknown Track")
        } else {
            &self.title
        }
    }

    pub fn display_artist(&self) -> &str {
        if self.artist.is_empty() {
            "Unknown Artist"
        } else {
            &self.artist
        }
    }

    pub fn display_album(&self) -> &str {
        if self.album.is_empty() {
            "Unknown Album"
        } else {
            &self.album
        }
    }

    pub fn spec_badge(&self) -> String {
        crate::audio::formats::format_audio_badge(
            &self.codec,
            self.bit_depth,
            self.sample_rate,
            self.bitrate_kbps,
        )
    }
}

#[derive(Debug, Clone)]
pub struct PlaylistRecord {
    pub id: i64,
    pub name: String,
    pub track_count: usize,
}

pub struct LibraryDb {
    conn: Connection,
}

impl LibraryDb {
    pub fn open(db_path: &Path) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = Connection::open(db_path)?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA foreign_keys = ON;
            ",
        )?;
        let db = Self { conn };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> Result<()> {
        self.conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS tracks (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                path TEXT NOT NULL UNIQUE,
                title TEXT NOT NULL,
                artist TEXT NOT NULL,
                album TEXT NOT NULL,
                track_no INTEGER,
                year INTEGER,
                duration_secs REAL NOT NULL DEFAULT 0.0,
                codec TEXT NOT NULL DEFAULT '',
                sample_rate INTEGER,
                bit_depth INTEGER,
                bitrate_kbps INTEGER,
                replay_gain_db REAL NOT NULL DEFAULT 0.0,
                favorite INTEGER NOT NULL DEFAULT 0,
                hidden INTEGER NOT NULL DEFAULT 0,
                date_added INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
            );

            CREATE INDEX IF NOT EXISTS idx_tracks_title ON tracks(title);
            CREATE INDEX IF NOT EXISTS idx_tracks_artist ON tracks(artist);
            CREATE INDEX IF NOT EXISTS idx_tracks_album ON tracks(album);

            CREATE TABLE IF NOT EXISTS playlists (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL UNIQUE,
                created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
            );

            CREATE TABLE IF NOT EXISTS playlist_tracks (
                playlist_id INTEGER NOT NULL,
                track_id INTEGER NOT NULL,
                position INTEGER NOT NULL,
                PRIMARY KEY (playlist_id, track_id),
                FOREIGN KEY (playlist_id) REFERENCES playlists(id) ON DELETE CASCADE,
                FOREIGN KEY (track_id) REFERENCES tracks(id) ON DELETE CASCADE
            );
            ",
        )?;
        Ok(())
    }

    pub fn upsert_track(&self, track: &TrackRecord) -> Result<i64> {
        let path_str = track.path.to_string_lossy().to_string();
        self.conn.execute(
            "
            INSERT INTO tracks (
                path, title, artist, album, track_no, year,
                duration_secs, codec, sample_rate, bit_depth, bitrate_kbps,
                replay_gain_db
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
            ON CONFLICT(path) DO UPDATE SET
                title = excluded.title,
                artist = excluded.artist,
                album = excluded.album,
                track_no = excluded.track_no,
                year = excluded.year,
                duration_secs = excluded.duration_secs,
                codec = excluded.codec,
                sample_rate = excluded.sample_rate,
                bit_depth = excluded.bit_depth,
                bitrate_kbps = excluded.bitrate_kbps,
                replay_gain_db = excluded.replay_gain_db
            ",
            params![
                path_str,
                track.title,
                track.artist,
                track.album,
                track.track_no,
                track.year,
                track.duration_secs,
                track.codec,
                track.sample_rate,
                track.bit_depth,
                track.bitrate_kbps,
                track.replay_gain_db,
            ],
        )?;

        let id = self.conn.query_row(
            "SELECT id FROM tracks WHERE path = ?1",
            params![path_str],
            |row| row.get(0),
        )?;
        Ok(id)
    }

    pub fn get_all_tracks(&self) -> Result<Vec<TrackRecord>> {
        let mut stmt = self.conn.prepare(
            "
            SELECT id, path, title, artist, album, track_no, year,
                   duration_secs, codec, sample_rate, bit_depth, bitrate_kbps,
                   replay_gain_db, favorite, hidden, date_added
            FROM tracks
            WHERE hidden = 0
            ORDER BY artist COLLATE NOCASE ASC, album COLLATE NOCASE ASC,
                     COALESCE(track_no, 999) ASC, title COLLATE NOCASE ASC
            ",
        )?;
        let rows = stmt.query_map([], map_track_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn find_by_path(&self, path: &Path) -> Result<Option<TrackRecord>> {
        let path_str = path.to_string_lossy().to_string();
        self.conn
            .query_row(
                "
                SELECT id, path, title, artist, album, track_no, year,
                       duration_secs, codec, sample_rate, bit_depth, bitrate_kbps,
                       replay_gain_db, favorite, hidden, date_added
                FROM tracks
                WHERE path = ?1
                ",
                params![path_str],
                map_track_row,
            )
            .optional()
            .map_err(Into::into)
    }

    pub fn set_favorite(&self, path: &Path, favorite: bool) -> Result<()> {
        self.conn.execute(
            "UPDATE tracks SET favorite = ?1 WHERE path = ?2",
            params![if favorite { 1 } else { 0 }, path.to_string_lossy().to_string()],
        )?;
        Ok(())
    }

    pub fn set_hidden(&self, path: &Path, hidden: bool) -> Result<()> {
        self.conn.execute(
            "UPDATE tracks SET hidden = ?1 WHERE path = ?2",
            params![if hidden { 1 } else { 0 }, path.to_string_lossy().to_string()],
        )?;
        Ok(())
    }

    pub fn create_playlist(&self, name: &str) -> Result<i64> {
        self.conn.execute(
            "INSERT OR IGNORE INTO playlists (name) VALUES (?1)",
            params![name.trim()],
        )?;
        let id = self.conn.query_row(
            "SELECT id FROM playlists WHERE name = ?1",
            params![name.trim()],
            |row| row.get(0),
        )?;
        Ok(id)
    }

    pub fn list_playlists(&self) -> Result<Vec<PlaylistRecord>> {
        let mut stmt = self.conn.prepare(
            "
            SELECT p.id, p.name, COUNT(pt.track_id)
            FROM playlists p
            LEFT JOIN playlist_tracks pt ON pt.playlist_id = p.id
            GROUP BY p.id
            ORDER BY p.name COLLATE NOCASE ASC
            ",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(PlaylistRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                track_count: row.get::<_, i64>(2)? as usize,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn add_track_to_playlist(&self, playlist_id: i64, track_id: i64) -> Result<()> {
        let pos: i64 = self.conn.query_row(
            "SELECT COALESCE(MAX(position), -1) + 1 FROM playlist_tracks WHERE playlist_id = ?1",
            params![playlist_id],
            |row| row.get(0),
        )?;
        self.conn.execute(
            "INSERT OR IGNORE INTO playlist_tracks (playlist_id, track_id, position) VALUES (?1, ?2, ?3)",
            params![playlist_id, track_id, pos],
        )?;
        Ok(())
    }
}

fn map_track_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<TrackRecord> {
    let path_str: String = row.get(1)?;
    Ok(TrackRecord {
        id: row.get(0)?,
        path: PathBuf::from(path_str),
        title: row.get(2)?,
        artist: row.get(3)?,
        album: row.get(4)?,
        track_no: row.get(5)?,
        year: row.get(6)?,
        duration_secs: row.get(7)?,
        codec: row.get(8)?,
        sample_rate: row.get(9)?,
        bit_depth: row.get(10)?,
        bitrate_kbps: row.get(11)?,
        replay_gain_db: row.get(12)?,
        favorite: row.get::<_, i64>(13)? != 0,
        hidden: row.get::<_, i64>(14)? != 0,
        date_added: row.get(15)?,
    })
}
