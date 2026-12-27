ALTER TABLE Folder
    ADD COLUMN PrivacyPreview
        VARCHAR(255)
        DEFAULT NULL
        AFTER Color;

ALTER TABLE Member
    ADD COLUMN PrivacyPreview
        VARCHAR(255)
        DEFAULT NULL
        AFTER Color;

ALTER TABLE CustomField
    ADD COLUMN PrivacyPreview
        VARCHAR(255)
        DEFAULT NULL
        AFTER Config;

ALTER TABLE PhotoAlbum
    ADD COLUMN PrivacyPreview
        VARCHAR(255)
        DEFAULT NULL
        AFTER PhotoUrls;

ALTER TABLE Friend
    ADD COLUMN PrivacyPreview
        VARCHAR(255)
        DEFAULT NULL
        AFTER FriendId;