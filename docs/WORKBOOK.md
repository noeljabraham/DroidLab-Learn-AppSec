# Defensive Kotlin workbook

Use a separate learning branch. Save the [reference implementation](../android/src/main/java/academy/droidlab/Controls.kt), then put the [starter](../curriculum/Controls.starter.kt) in its place as Controls.kt. Run the [tests](../android/src/test/java/academy/droidlab/ControlsTest.kt) from android/ with `./gradlew testShopeasyDebugUnitTest`. On Windows run gradlew.bat. Tests initially fail by design. Implement one function at a time. The launcher never compiles arbitrary code submitted through the web.

* LAB-035 — decide whether the synthetic session is valid at 99, 100 and 101 when expiry is 100. Enforce an exclusive upper bound. Real services must also enforce validity independently.
* LAB-054 and LAB-097 — parse a proposed quantity and reject malformed, overflowing, negative, zero and out-of-stock input. Test both endpoints. Add a stock-of-one example. The ShopEasy practice uses this control.
* LAB-057 — return generic notification text while locked. Test a message that contains a synthetic student identifier. Confirm the unprotected preview is available only when unlocked. This is a formatting function, not a substitute for platform notification policy.
* LAB-058 — the diagnostic function takes only an integer status. Produce the expected status string. Explain why excluding account data from its signature is useful.
* LAB-060 — require both a non-debug build and a restrictive cleartext policy. Test the truth table. Inspect the actual manifest separately.

Compare against the reference after your tests pass. Attach the test report from android/build/reports/tests to the instructor review outside the web app. The exercise is optional and separate from local case XP.
