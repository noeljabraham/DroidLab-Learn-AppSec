import { chromium, expect } from "@playwright/test";
const browser = await chromium.launch({ channel: "chrome" });
try {
  const portal = "http://127.0.0.1:8788";
  const p = await browser.newPage();
  const click = (name) => p.getByRole("button", { name, exact: true }).click();
  async function login(key) {
    await p.goto(portal);
    await p.locator("#key").fill(key);
    await click("Sign in");
    await expect(p.locator("#desk")).toBeVisible();
  }
  async function create(alias) {
    await p.locator("[name=alias]").fill(alias);
    await click("Apply");
    await expect(p.locator("#status")).toContainText("Credential shown once");
    return (await p.locator("#status").innerText()).split("\n").at(-1);
  }
  await login(process.env.ADMIN_TOKEN);
  await p.locator("[name=room]").fill("LabRoom");
  const instructor = await create("Tutor");
  await login(instructor);
  const student = await create("Learner");
  await p.locator("[name=action]").selectOption("assign");
  await p.locator("[name=due]").fill("2027-01-01");
  await click("Apply");
  await expect(p.locator("#status")).toHaveText("Saved");
  const learner = await browser.newPage();
  await learner.goto("http://127.0.0.1:8124");
  const use = (name) =>
    learner.getByRole("button", { name, exact: true }).click();
  await use("Start Learning");
  await learner.getByRole("switch", { name: "Camera" }).click();
  await use("Submit experiment");
  await use("End session");
  await learner.locator("aside").getByText("Profile").click();
  await learner.getByLabel("Classroom URL").fill(portal);
  await learner.getByLabel("Student credential").fill(student);
  learner.on("dialog", (dialog) => dialog.accept());
  await use("Enable session sync");
  await expect(learner.getByText(/Classroom synced/)).toBeVisible();
  await click("Show classroom");
  await expect(p.locator("#report")).toContainText("Browser simulation");
  await p.screenshot({ path: "../../docs/classroom.png" });
  console.log(
    "Admin, enrollment, assignment, explicit student sync and teacher view passed",
  );
} finally {
  await browser.close();
}
