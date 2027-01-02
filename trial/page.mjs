import { chromium, webkit } from "playwright";
import { readFileSync } from "node:fs";

const script = (file) => readFileSync(file, "utf8").split('const SCRIPT: &str = r#"')[1].split('"#;')[0];
for (const [name, engine] of [["webkit", webkit], ["chromium", chromium]])
  for (const which of ["old", "new"])
    for (const plain of [false, true]) {
      const browser = await engine.launch();
      const page = await browser.newPage();
      const area = plain ? '<textarea id="area"></textarea>' : '<div id="area" contenteditable="true"></div>';
      await page.setContent(
        `<body>${area}<script>window.told=[];window.ipc={postMessage:(m)=>told.push(m)};${script(which + ".rs")}</script></body>`,
      );
      const clear = () => page.evaluate(() => { told.length = 0; });
      const out = {};
      for (const [keys, what] of [["Control+Enter", "send"], ["Control+s", "save"], ["Escape", "close"]]) {
        await page.focus("#area");
        await page.waitForTimeout(300);
        await clear();
        await page.keyboard.type(what + "words");
        await page.keyboard.press(keys);
        await page.waitForTimeout(400);
        const told = await page.evaluate(() => told.slice());
        const at = told.indexOf(what + ":");
        out[what] = at > 0 && told.slice(0, at).some((m) => m.startsWith("body:") && m.includes(what + "words"));
      }
      await clear();
      await page.keyboard.type("blurred");
      out.blur = await page.evaluate(() => { document.activeElement.blur(); return told.some((m) => m.includes("blurred")); });
      await clear();
      await page.waitForTimeout(300);
      out.quietAfter = (await page.evaluate(() => told.length)) === 0;
      console.log(name, which, plain ? "plain" : "rich", JSON.stringify(out));
      await browser.close();
    }
