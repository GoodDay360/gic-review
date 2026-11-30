-- Video languages: the language a video is spoken in, used to filter videos. Managers add
-- more from the dashboard (signed in, not with an API key). English (id 1) is the default:
-- videos added before languages existed, and videos added without one, are English.
CREATE TABLE video_languages (
    id         BIGINT      NOT NULL AUTO_INCREMENT PRIMARY KEY,
    name       VARCHAR(50) NOT NULL,
    created_by BIGINT      NULL,
    created_at DATETIME    NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE KEY uq_video_languages_name (name),
    CONSTRAINT fk_video_languages_created_by FOREIGN KEY (created_by) REFERENCES users (id) ON DELETE SET NULL
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_unicode_ci;

INSERT INTO video_languages (id, name) VALUES (1, 'English'), (2, 'Khmer');

ALTER TABLE videos
    ADD COLUMN language_id BIGINT NOT NULL DEFAULT 1 AFTER description,
    ADD KEY idx_videos_language (language_id),
    ADD CONSTRAINT fk_videos_language FOREIGN KEY (language_id) REFERENCES video_languages (id) ON DELETE RESTRICT;

ALTER TABLE video_uploads
    ADD COLUMN language_id BIGINT NOT NULL DEFAULT 1 AFTER description,
    ADD CONSTRAINT fk_video_uploads_language FOREIGN KEY (language_id) REFERENCES video_languages (id) ON DELETE RESTRICT;
