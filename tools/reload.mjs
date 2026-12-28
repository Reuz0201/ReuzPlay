import { copyFileSync, mkdirSync, readdirSync, renameSync, statSync, unlinkSync, watch, writeFileSync } from 'node:fs'
import { randomUUID } from 'node:crypto'
import { spawnSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'

process.chdir(fileURLToPath(new URL('../', import.meta.url)))
const live = 'target/hot/live'
function publish() {
  const build = spawnSync('cargo', ['build', '--locked', '--profile', 'hot', '-p', 'westplay-plugin',
    '--example', 'reuzplay_core'], { stdio: 'inherit' })
  if (build.error) throw build.error
  if (build.status !== 0) throw new Error('Build failed. Previous DLL stays active.')
  mkdirSync(live, { recursive: true })
  const id = randomUUID().replaceAll('-', '')
  copyFileSync('target/hot/examples/reuzplay_core.dll', live + '/core-' + id + '.dll')
  const temp = live + '/' + id + '.tmp'
  writeFileSync(temp, id)
  renameSync(temp, live + '/current')
  console.log('Published ' + id + '. Check plugin.log for hot: activated.')
  for (const name of readdirSync(live)) {
    if (!/^core-[a-f0-9]{32}\.dll$/.test(name) || name.includes(id)) continue
    const path = live + '/' + name
    try {
      if (Date.now() - statSync(path).mtimeMs > 3600000) unlinkSync(path)
    } catch { /* Another session can still have this version loaded. */ }
  }
}

if (process.argv.includes('--watch')) {
  let timer
  function rebuild() {
    try { publish() } catch (error) { console.error(error.message) }
  }
  watch('crates/plugin/hot', (_, name) => {
    if (name && !name.endsWith('.rs')) return
    clearTimeout(timer)
    timer = setTimeout(rebuild, 350)
  })
  console.log('Watching crates/plugin/hot. Ctrl+C to stop.')
  rebuild()
} else {
  publish()
}
