-- Initial schema for GIC Review (MySQL 8).
-- Consolidated from the earlier incremental migrations; keep this file immutable once applied.

CREATE TABLE IF NOT EXISTS users (
    id                BIGINT       NOT NULL AUTO_INCREMENT PRIMARY KEY,
    email             VARCHAR(255) NOT NULL,
    password_hash     VARCHAR(255) NOT NULL,
    session_version   INT          NOT NULL DEFAULT 0,
    env_password_hash VARCHAR(255) NULL,
    display_name      VARCHAR(100) NOT NULL,
    role              ENUM('admin', 'manager') NOT NULL DEFAULT 'manager',
    is_active         BOOLEAN      NOT NULL DEFAULT TRUE,
    created_by        BIGINT       NULL,
    created_at        DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at        DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    UNIQUE KEY uq_users_email (email),
    CONSTRAINT fk_users_created_by FOREIGN KEY (created_by) REFERENCES users (id) ON DELETE SET NULL
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS categories (
    id              BIGINT       NOT NULL AUTO_INCREMENT PRIMARY KEY,
    slug            VARCHAR(100) NOT NULL,
    name            VARCHAR(100) NOT NULL,
    description     TEXT         NULL,
    sort_order      INT          NOT NULL DEFAULT 0,
    created_by      BIGINT       NULL,
    shared_with_all BOOLEAN      NOT NULL DEFAULT FALSE,
    created_at      DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at      DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    UNIQUE KEY uq_categories_slug (slug),
    CONSTRAINT fk_categories_created_by FOREIGN KEY (created_by) REFERENCES users (id) ON DELETE SET NULL
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS subjects (
    id              BIGINT       NOT NULL AUTO_INCREMENT PRIMARY KEY,
    category_id     BIGINT       NOT NULL,
    slug            VARCHAR(100) NOT NULL,
    name            VARCHAR(150) NOT NULL,
    description     TEXT         NULL,
    color           VARCHAR(20)  NOT NULL DEFAULT 'mauve',
    sort_order      INT          NOT NULL DEFAULT 0,
    shared_with_all BOOLEAN      NOT NULL DEFAULT FALSE,
    created_at      DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at      DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    UNIQUE KEY uq_subjects_category_slug (category_id, slug),
    KEY idx_subjects_category (category_id, sort_order),
    CONSTRAINT fk_subjects_category FOREIGN KEY (category_id) REFERENCES categories (id) ON DELETE RESTRICT
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS interactive_reviews (
    id             BIGINT       NOT NULL AUTO_INCREMENT PRIMARY KEY,
    subject_id     BIGINT       NOT NULL,
    title          VARCHAR(200) NOT NULL,
    slug           VARCHAR(100) NOT NULL,
    r2_key         VARCHAR(255) NOT NULL,
    sort_order     INT          NOT NULL DEFAULT 0,
    is_published   BOOLEAN      NOT NULL DEFAULT FALSE,
    created_by     BIGINT       NULL,
    images_indexed BOOLEAN      NOT NULL DEFAULT FALSE,
    created_at     DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at     DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    UNIQUE KEY uq_reviews_subject_slug (subject_id, slug),
    KEY idx_reviews_r2_key (r2_key),
    CONSTRAINT fk_reviews_subject FOREIGN KEY (subject_id) REFERENCES subjects (id) ON DELETE RESTRICT,
    CONSTRAINT fk_reviews_created_by FOREIGN KEY (created_by) REFERENCES users (id) ON DELETE SET NULL
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS review_images (
    review_id BIGINT       NOT NULL,
    image_key VARCHAR(255) NOT NULL,
    PRIMARY KEY (review_id, image_key),
    KEY idx_review_images_image_key (image_key),
    CONSTRAINT fk_review_images_review FOREIGN KEY (review_id)
        REFERENCES interactive_reviews (id) ON DELETE CASCADE
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS quizzes (
    id              BIGINT       NOT NULL AUTO_INCREMENT PRIMARY KEY,
    subject_id      BIGINT       NOT NULL,
    title           VARCHAR(200) NOT NULL,
    description     TEXT         NULL,
    cover_image_key VARCHAR(255) NULL,
    is_published    BOOLEAN      NOT NULL DEFAULT FALSE,
    created_by      BIGINT       NULL,
    created_at      DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at      DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    KEY idx_quizzes_subject (subject_id),
    KEY idx_quizzes_cover_image_key (cover_image_key),
    CONSTRAINT fk_quizzes_subject FOREIGN KEY (subject_id) REFERENCES subjects (id) ON DELETE RESTRICT,
    CONSTRAINT fk_quizzes_created_by FOREIGN KEY (created_by) REFERENCES users (id) ON DELETE SET NULL
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS questions (
    id                    BIGINT       NOT NULL AUTO_INCREMENT PRIMARY KEY,
    quiz_id               BIGINT       NOT NULL,
    position              INT          NOT NULL DEFAULT 0,
    prompt                TEXT         NULL,
    image_key             VARCHAR(255) NULL,
    image_alt             VARCHAR(255) NULL,
    answer_text           TEXT         NULL,
    answer_image_key      VARCHAR(255) NULL,
    answer_image_alt      VARCHAR(255) NULL,
    explanation           TEXT         NULL,
    explanation_image_key VARCHAR(255) NULL,
    multi_select          BOOLEAN      NOT NULL DEFAULT FALSE,
    text_format           VARCHAR(16)  NOT NULL DEFAULT 'plain',
    created_at            DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at            DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    KEY idx_questions_quiz (quiz_id, position),
    KEY idx_questions_image_key (image_key),
    KEY idx_questions_answer_image_key (answer_image_key),
    KEY idx_questions_explanation_image_key (explanation_image_key),
    CONSTRAINT fk_questions_quiz FOREIGN KEY (quiz_id) REFERENCES quizzes (id) ON DELETE CASCADE
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS question_options (
    id          BIGINT       NOT NULL AUTO_INCREMENT PRIMARY KEY,
    question_id BIGINT       NOT NULL,
    position    INT          NOT NULL DEFAULT 0,
    text        TEXT         NULL,
    image_key   VARCHAR(255) NULL,
    image_alt   VARCHAR(255) NULL,
    is_correct  BOOLEAN      NOT NULL DEFAULT FALSE,
    KEY idx_options_question (question_id, position),
    KEY idx_options_image_key (image_key),
    CONSTRAINT fk_options_question FOREIGN KEY (question_id) REFERENCES questions (id) ON DELETE CASCADE
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS api_keys (
    id           BIGINT       NOT NULL AUTO_INCREMENT PRIMARY KEY,
    user_id      BIGINT       NOT NULL,
    name         VARCHAR(100) NOT NULL,
    key_prefix   VARCHAR(16)  NOT NULL,
    key_hash     CHAR(64)     NOT NULL,
    scopes       VARCHAR(255) NOT NULL,
    expires_at   DATETIME     NULL,
    last_used_at DATETIME     NULL,
    revoked_at   DATETIME     NULL,
    created_at   DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE KEY uq_api_keys_hash (key_hash),
    KEY idx_api_keys_user (user_id),
    CONSTRAINT fk_api_keys_user FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS category_shares (
    category_id BIGINT   NOT NULL,
    user_id     BIGINT   NOT NULL,
    granted_by  BIGINT   NULL,
    created_at  DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (category_id, user_id),
    KEY idx_category_shares_user (user_id),
    CONSTRAINT fk_category_shares_category FOREIGN KEY (category_id) REFERENCES categories (id) ON DELETE CASCADE,
    CONSTRAINT fk_category_shares_user FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE,
    CONSTRAINT fk_category_shares_granted_by FOREIGN KEY (granted_by) REFERENCES users (id) ON DELETE SET NULL
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS subject_shares (
    subject_id BIGINT   NOT NULL,
    user_id    BIGINT   NOT NULL,
    granted_by BIGINT   NULL,
    created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (subject_id, user_id),
    KEY idx_subject_shares_user (user_id),
    CONSTRAINT fk_subject_shares_subject FOREIGN KEY (subject_id) REFERENCES subjects (id) ON DELETE CASCADE,
    CONSTRAINT fk_subject_shares_user FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE,
    CONSTRAINT fk_subject_shares_granted_by FOREIGN KEY (granted_by) REFERENCES users (id) ON DELETE SET NULL
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS video_languages (
    id         BIGINT      NOT NULL AUTO_INCREMENT PRIMARY KEY,
    name       VARCHAR(50) NOT NULL,
    created_by BIGINT      NULL,
    created_at DATETIME    NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE KEY uq_video_languages_name (name),
    CONSTRAINT fk_video_languages_created_by FOREIGN KEY (created_by) REFERENCES users (id) ON DELETE SET NULL
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_unicode_ci;
INSERT IGNORE INTO video_languages (id, name) VALUES (1, 'English'), (2, 'Khmer');
ALTER TABLE video_languages AUTO_INCREMENT = 3;

CREATE TABLE IF NOT EXISTS videos (
    id               BIGINT       NOT NULL AUTO_INCREMENT PRIMARY KEY,
    subject_id       BIGINT       NOT NULL,
    title            VARCHAR(200) NOT NULL,
    description      TEXT         NULL,
    language_id      BIGINT       NOT NULL DEFAULT 1,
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
    KEY idx_videos_language (language_id),
    CONSTRAINT fk_videos_subject FOREIGN KEY (subject_id) REFERENCES subjects (id) ON DELETE RESTRICT,
    CONSTRAINT fk_videos_language FOREIGN KEY (language_id) REFERENCES video_languages (id) ON DELETE RESTRICT,
    CONSTRAINT fk_videos_created_by FOREIGN KEY (created_by) REFERENCES users (id) ON DELETE SET NULL
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS video_uploads (
    id           CHAR(36)     NOT NULL PRIMARY KEY,
    session_url  TEXT         NOT NULL,
    subject_id   BIGINT       NOT NULL,
    title        VARCHAR(200) NOT NULL,
    description  TEXT         NULL,
    language_id  BIGINT       NOT NULL DEFAULT 1,
    sort_order   INT          NOT NULL DEFAULT 0,
    is_published BOOLEAN      NOT NULL DEFAULT FALSE,
    size         BIGINT       NOT NULL,
    received     BIGINT       NOT NULL DEFAULT 0,
    created_by   BIGINT       NOT NULL,
    created_at   DATETIME     NOT NULL DEFAULT CURRENT_TIMESTAMP,
    KEY idx_video_uploads_created (created_at),
    CONSTRAINT fk_video_uploads_subject FOREIGN KEY (subject_id) REFERENCES subjects (id) ON DELETE CASCADE,
    CONSTRAINT fk_video_uploads_language FOREIGN KEY (language_id) REFERENCES video_languages (id) ON DELETE RESTRICT,
    CONSTRAINT fk_video_uploads_user FOREIGN KEY (created_by) REFERENCES users (id) ON DELETE CASCADE
) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_unicode_ci;

-- Seed data: one default category and one subject.
INSERT IGNORE INTO categories (slug, name, description, sort_order)
VALUES ('general', 'General', 'Rename this category (e.g. I4) in the admin dashboard.', 0);

INSERT IGNORE INTO subjects (category_id, slug, name, description, color, sort_order)
VALUES ((SELECT id FROM categories WHERE slug = 'general'),
        'hci', 'Human Computer Interaction',
        'Usability, user-centred design, interaction principles and evaluation methods.',
        'mauve', 0);
