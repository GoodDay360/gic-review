-- Videos: hosted on YouTube, embedded on the subject's Videos page. A subject can have many.
-- `uploaded_by_site` is TRUE when the backend uploaded the file to the site's YouTube channel
-- (deleting the video here then also deletes it on YouTube); FALSE when an existing YouTube
-- link was added (deleting here leaves the YouTube video alone).
CREATE TABLE videos (
    id               BIGINT       NOT NULL AUTO_INCREMENT PRIMARY KEY,
    subject_id       BIGINT       NOT NULL,
    title            VARCHAR(200) NOT NULL,
    description      TEXT         NULL,
    youtube_id       VARCHAR(32)  NOT NULL,
    embed_url        VARCHAR(255) NOT NULL,
    uploaded_by_site BOOLEAN      NOT NULL DEFAULT FALSE,
    sort_order       INT          NOT NULL DEFAULT 0,
    is_published     BOOLEAN      NOT NULL DEFAULT FALSE,
    created_by       BIGINT       NULL,
    created_at       DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at       DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    KEY idx_videos_subject (subject_id, sort_order),
    KEY idx_videos_youtube (youtube_id),
    CONSTRAINT fk_videos_subject FOREIGN KEY (subject_id) REFERENCES subjects (id) ON DELETE RESTRICT,
    CONSTRAINT fk_videos_created_by FOREIGN KEY (created_by) REFERENCES users (id) ON DELETE SET NULL
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_unicode_ci;

-- Video uploads in progress. The browser sends the file in pieces; the backend streams each
-- piece to the YouTube resumable session at `session_url` (a secret: it authorises the
-- upload). When YouTube has the whole file, the video row is created from these values and
-- this row is deleted. Abandoned rows are removed after YouTube's session lifetime (a week).
CREATE TABLE video_uploads (
    id           CHAR(36)     NOT NULL PRIMARY KEY,
    session_url  TEXT         NOT NULL,
    subject_id   BIGINT       NOT NULL,
    title        VARCHAR(200) NOT NULL,
    description  TEXT         NULL,
    sort_order   INT          NOT NULL DEFAULT 0,
    is_published BOOLEAN      NOT NULL DEFAULT FALSE,
    size         BIGINT       NOT NULL,
    received     BIGINT       NOT NULL DEFAULT 0,
    created_by   BIGINT       NOT NULL,
    created_at   DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP,
    KEY idx_video_uploads_created (created_at),
    CONSTRAINT fk_video_uploads_subject FOREIGN KEY (subject_id) REFERENCES subjects (id) ON DELETE CASCADE,
    CONSTRAINT fk_video_uploads_user FOREIGN KEY (created_by) REFERENCES users (id) ON DELETE CASCADE
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_unicode_ci;
