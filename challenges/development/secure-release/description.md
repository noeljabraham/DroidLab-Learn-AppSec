# The Secure Release

Before publishing the fictional ShopEasy v2.4 training build, you must remediate four release-blocking security findings:

1. An internal sync receiver is marked `android:exported="true"`.
2. `network_security_config.xml` allows `cleartextTrafficPermitted="true"`.
3. `android:debuggable="true"` and verbose token logging are enabled.
4. Deep-link quantity input lacks bounds validation (`1..99`).

Complete the release security checklist and verify all four controls.
