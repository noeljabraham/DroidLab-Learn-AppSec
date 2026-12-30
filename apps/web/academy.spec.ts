import { test, expect } from "@playwright/test";
test("static simulation, persistence and reset", async ({ page }) => {
  const button = (name: string) =>
    page.getByRole("button", { name, exact: true });
  for (const [width, height] of [
    [1440, 950],
    [1280, 800],
    [390, 844],
  ]) {
    await page.setViewportSize({ width, height });
    await page.goto("/");
    await expect(button("Start Learning")).toBeVisible();
    expect(
      await page.evaluate(() => document.body.scrollWidth),
    ).toBeLessThanOrEqual(width);
    if (width === 1440) await page.screenshot({ path: "../../docs/home.png" });
  }
  await page.setViewportSize({ width: 1280, height: 800 });
  await button("Start Learning").click();
  await button("Submit experiment").click();
  await expect(page.getByText("0%", { exact: true })).toBeVisible();
  for (const name of ["Camera", "Microphone", "Contacts", "Location"])
    await page.getByRole("switch", { name }).click();
  await button("Check answer").click();
  await expect(page.getByText("80%", { exact: true })).toBeVisible();
  await page.screenshot({ path: "../../docs/workspace.png" });
  await button("Calculator").click();
  for (const k of "2+3=") await button(k).click();
  await button("Submit experiment").click();
  await expect(page.getByText(/Complete · \+100 XP/)).toBeVisible();
  await button("Submit experiment").click();
  await expect(page.getByText(/Complete · \+0 XP/)).toBeVisible();
  await button("Reset experiment").click();
  await button("Save progress").click();
  await expect(page.getByText(/Progress saved/)).toBeVisible();
  await page.reload();
  await button("Learn").click();
  await expect(page.getByText("100 XP", { exact: true })).toBeVisible();
  await button("Resume LAB-001").click();
  await expect(page.getByRole("switch", { checked: true })).toHaveCount(4);
});
test("catalog and decisions", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("navigation").getByText("Labs").click();
  expect(await page.locator(".labcard").count()).toBeGreaterThanOrEqual(120);
  await page.getByPlaceholder("Search laboratories").fill("LAB-058");
  await page.locator(".labcard").click();
  await page.locator(".choice").first().click();
  await page.getByText("Check answer").click();
  await expect(page.locator(".panels progress")).toBeVisible();
});
