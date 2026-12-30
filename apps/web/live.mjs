import { chromium, expect } from "@playwright/test";
import { execFileSync } from "node:child_process";
import { randomUUID } from "node:crypto";
process.env.PYTHONPATH = "../..";
const browser = await chromium.launch({ channel: "chrome" });
try {
  const page = await browser.newPage({
    viewport: { width: 1440, height: 960 },
  });
  await page.addInitScript(
    (name) => (localStorage.learner = name),
    "QA-" + randomUUID(),
  );
  await page.goto(process.env.LOCAL_URL);
  const button = (name) => page.getByRole("button", { name, exact: true });
  await expect(page.getByText(/Android online/)).toBeVisible({
    timeout: 30000,
  });
  await page.getByRole("navigation").getByText("Playground").click();
  await page.getByRole("button", { name: /Android • Online/ }).click();
  await button("Prepare lab").click();
  await expect(page.getByText(/Initial state prepared/)).toBeVisible({
    timeout: 60000,
  });
  await expect(
    page.getByRole("img", { name: "Live training emulator" }),
  ).toBeVisible({ timeout: 20000 });
  await button("Check answer").click();
  await expect(page.getByText("0%", { exact: true })).toBeVisible();
  execFileSync(
    "../../.venv/bin/python",
    [
      "-c",
      `from apps.companion import device as d
for p in d.PERMS:d.shell("pm","revoke","academy.droidlab.calcplus","android.permission."+p)`,
    ],
    { cwd: process.cwd() },
  );
  await button("Open app").click();
  await button("Check answer").click();
  await expect(page.getByText("80%", { exact: true })).toBeVisible();
  await page.waitForTimeout(2000);
  await page.screenshot({ path: "../../docs/device.png" });
  const coords = JSON.parse(
    execFileSync("../../.venv/bin/python", [
      "-c",
      `from apps.companion import device as d
import xml.etree.ElementTree as et,re,json
d.shell("uiautomator","dump","/data/local/tmp/droidlab.xml")
root=et.fromstring(d.shell("cat","/data/local/tmp/droidlab.xml"))
w,h=map(int,re.findall(r"(\\d+)x(\\d+)",d.shell("wm","size"))[-1])
out=[]
for k in "2+3=":
    n=next(n for n in root.iter() if n.get("text")==k and n.get("package")=="academy.droidlab.calcplus")
    x,y,r,b=map(int,re.findall(r"\\d+",n.get("bounds")))
    out.append([(x+r)/2/w,(y+b)/2/h])
print(json.dumps(out))`,
    ]),
  );
  for (const [x, y] of coords) {
    const box = await page
      .getByRole("img", { name: "Live training emulator" })
      .boundingBox();
    await page.mouse.click(box.x + box.width * x, box.y + box.height * y);
    await expect(button("Submit experiment")).toBeEnabled();
  }
  await button("Submit experiment").click();
  await expect(page.getByText(/Complete · \+100 XP/)).toBeVisible({
    timeout: 15000,
  });
  await button("Submit experiment").click();
  await expect(page.getByText(/Complete · \+0 XP/)).toBeVisible();
  await button("Reset experiment").click();
  await expect(page.getByText(/Initial state restored/)).toBeVisible({
    timeout: 60000,
  });
  await page.reload();
  await expect(page.getByText("100 XP", { exact: true })).toBeVisible();
  console.log("Local browser to emulator, reset and SQLite persistence passed");
} finally {
  await browser.close();
}
