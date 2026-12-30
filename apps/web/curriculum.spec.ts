import { test, expect } from "@playwright/test";
import { readFileSync } from "node:fs";
import { empty, grade, score, Lab } from "./app/store";
const labs: Lab[] = JSON.parse(readFileSync("public/labs.json", "utf8"));
test("all cases have executable mutually exclusive success rules", () => {
  for (const l of labs) {
    expect(score(l, grade(l, empty()))).toBe(0);
    if (l.fixture) {
      let full = 0;
      for (const value of [0, 1, 2])
        for (const pick of [0, 1]) {
          const s = score(l, grade(l, { ...empty(), pick, value }));
          expect(s).toBe(
            (l.fixture.target === value ? 60 : 0) +
              (l.answer === pick ? 40 : 0),
          );
          if (s === 100) full++;
        }
      expect(full).toBe(1);
    }
  }
});
test("complete a module, issue a local certificate and export backup", async ({
  page,
}) => {
  test.setTimeout(90000);
  await page.goto("/");
  const button = (name: string) =>
    page.getByRole("button", { name, exact: true });
  for (const l of labs.filter((l) => l.module === "Secure data storage")) {
    await page
      .getByRole("navigation")
      .getByText("Labs", { exact: true })
      .click();
    await page.getByPlaceholder("Search laboratories").fill(l.id);
    await page.locator(".labcard").click();
    await page
      .locator(".screen select")
      .selectOption(String(l.fixture!.target));
    await button("Check answer").click();
    await expect(page.getByText("60%", { exact: true })).toBeVisible();
    await page.locator(".choice").nth(l.answer).click();
    await button("Submit experiment").click();
    await expect(page.getByText(/Complete · \+100 XP/)).toBeVisible();
  }
  await button("End session").click();
  await page.locator("aside").getByText("Certificates").click();
  await expect(page.locator("article")).toContainText("Secure data storage");
  await page.locator("aside").getByText("Profile").click();
  const [backup] = await Promise.all([
    page.waitForEvent("download"),
    button("Back up progress").click(),
  ]);
  page.once("dialog", (d) => d.accept());
  await button("Delete profile data").click();
  await expect(page.getByText(/Profile cleared/)).toBeVisible();
  await page.getByLabel("Import backup").setInputFiles(await backup.path());
  await expect(page.getByText(/Progress saved/)).toBeVisible();
  await page.locator("aside").getByText("Dashboard").click();
  await expect(page.getByText("1000 XP", { exact: true })).toBeVisible();
  await page.locator("aside").getByText("Certificates").click();
  await expect(page.locator("article")).toContainText("Secure data storage");
});
