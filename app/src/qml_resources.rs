//! QML resources bundled into the binary through Qt's resource system.

qmetaobject::qrc! {
    pub qml_resources,
    "qml" as "qml" {
        "Main.qml",
        "Theme.qml",
        "components/AppIcon.qml",
        "components/Badge.qml",
        "components/BrandMark.qml",
        "components/KeyCard.qml",
        "components/Notice.qml",
        "components/PillButton.qml",
        "pages/SearchPage.qml",
        "pages/VerifyPage.qml",
        "pages/SubmitPage.qml",
        "pages/SettingsPage.qml",
    }
}
