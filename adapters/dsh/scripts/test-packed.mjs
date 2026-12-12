import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { copyFile, mkdir, mkdtemp, readFile, readdir, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const CORDIS_VERSIONS = new Map([
  ['0.2.2-alpha.2', ['4.0.6-alpha.1', '1.0.11-alpha.1', '1.0.7-alpha.1', '1.0.6-alpha.1']],
  ['0.2.2-alpha.3', ['4.0.6-alpha.2', '1.0.11-alpha.2', '1.0.7-alpha.2', '1.0.6-alpha.2']],
  ['0.2.2-rc.1', ['4.1.0', '1.1.0', '1.1.0', '1.1.0']],
  ['0.2.2-rc.5', ['4.1.0', '1.1.0', '1.1.0', '1.1.0']],
  ['0.2.3-alpha.3', ['4.2.0-alpha.2', '1.2.0-alpha.2', '1.2.0-alpha.2', '1.2.0-alpha.2']],
  ['0.3.0-rc.1', ['4.2.0', '1.2.0', '1.2.0', '1.2.0']],
])
const DSH_FAMILY_PACKAGES = [
  '@deepseek-ai/dsh-agent',
  '@deepseek-ai/dsh-attachment-local',
  '@deepseek-ai/dsh-attachment',
  '@deepseek-ai/dsh-brand',
  '@deepseek-ai/dsh-fs-local',
  '@deepseek-ai/dsh-fs-observation-policy',
  '@deepseek-ai/dsh-fs',
  '@deepseek-ai/dsh-home-paths',
  '@deepseek-ai/dsh-http-proxy',
  '@deepseek-ai/dsh-jobs-local',
  '@deepseek-ai/dsh-jobs',
  '@deepseek-ai/dsh-llm',
  '@deepseek-ai/dsh-output-retention',
  '@deepseek-ai/dsh-ptc-runtime',
  '@deepseek-ai/dsh-ptc-runtime-node',
  '@deepseek-ai/dsh-sandbox',
  '@deepseek-ai/dsh-sandbox-policy',
  '@deepseek-ai/dsh-scope',
  '@deepseek-ai/dsh-session',
  '@deepseek-ai/dsh-session-projection',
  '@deepseek-ai/dsh-shell',
  '@deepseek-ai/dsh-subprocess',
  '@deepseek-ai/dsh-system-prompt',
  '@deepseek-ai/dsh-timeout',
  '@deepseek-ai/dsh-tool-call-timeout-policy',
  '@deepseek-ai/dsh-tool-jobs',
  '@deepseek-ai/dsh-tools',
  '@deepseek-ai/dsh-typert-protocol',
  '@deepseek-ai/dsh-user-approval',
  '@deepseek-ai/dsh-util-crypto',
  '@deepseek-ai/dsh-util-values',
  '@deepseek-ai/dsh-working-directory',
]

const adapterRoot = fileURLToPath(new URL('../', import.meta.url))
const repositoryRoot = resolve(adapterRoot, '..', '..')
const nativeLibrary = join(
  repositoryRoot,
  'target',
  'debug',
  process.platform === 'win32'
    ? 'agentshim_napi.dll'
    : process.platform === 'darwin'
      ? 'libagentshim_napi.dylib'
      : 'libagentshim_napi.so',
)
const platformByRuntime = {
  'darwin-arm64': 'darwin-arm64',
  'linux-arm64': 'linux-arm64-gnu',
  'linux-x64': 'linux-x64-gnu',
  'win32-x64': 'win32-x64-msvc',
}
const platform = platformByRuntime[`${process.platform}-${process.arch}`]
if (platform === undefined) throw new Error(`packed smoke does not support ${process.platform}-${process.arch}`)
const entryManifest = JSON.parse(await readFile(join(adapterRoot, 'package.json'), 'utf8'))
const platformManifest = JSON.parse(await readFile(join(adapterRoot, 'npm', platform, 'package.json'), 'utf8'))
const TARGET_DSH_VERSION = entryManifest.devDependencies['@deepseek-ai/dsh-tools']
const dshPeerRange = entryManifest.peerDependencies['@deepseek-ai/dsh-tools']
const PUBLISHED_DSH_VERSIONS = dshPeerRange.split(' || ').filter(version => version !== '^0.2.2')
for (const [name, range] of Object.entries(entryManifest.peerDependencies)) {
  if (name.startsWith('@deepseek-ai/dsh-')) assert.equal(range, dshPeerRange, `${name} peer range drifted`)
}
for (const version of PUBLISHED_DSH_VERSIONS) {
  assert(CORDIS_VERSIONS.has(version), `missing exact Cordis versions for DSH ${version}`)
}
assert(PUBLISHED_DSH_VERSIONS.includes(TARGET_DSH_VERSION), 'development DSH must be in the supported matrix')

function run(program, args, options = {}) {
  const result = spawnSync(program, args, {
    encoding: 'utf8',
    stdio: 'inherit',
    shell: process.platform === 'win32',
    ...options,
  })
  if (result.error !== undefined) throw result.error
  if (result.status !== 0) throw new Error(`${program} ${args.join(' ')} exited with ${String(result.status)}`)
  return result
}

const pnpmCommand = process.platform === 'win32' ? 'pnpm.cmd' : 'pnpm'

function runPnpm(args, options = {}) {
  run(pnpmCommand, args, options)
}

const npmCommand = process.platform === 'win32' ? 'npm.cmd' : 'npm'

function publishedVersions(packageName) {
  const result = spawnSync(npmCommand, ['view', packageName, 'versions', '--json'], {
    encoding: 'utf8',
    shell: process.platform === 'win32',
    stdio: ['ignore', 'pipe', 'pipe'],
  })
  if (result.error !== undefined) throw result.error
  if (result.status !== 0) {
    throw new Error(`npm view ${packageName} versions failed: ${result.stderr.trim()}`)
  }
  const parsed = JSON.parse(result.stdout)
  return new Set(Array.isArray(parsed) ? parsed : [parsed])
}

function nativeRegistryPackage(version) {
  return version.startsWith('0.2.2-')
    ? '@deepseek-ai/dsh-tool-executor-native'
    : '@deepseek-ai/dsh-tool-registry-native'
}

function familyPackages(version) {
  return [
    ...DSH_FAMILY_PACKAGES,
    nativeRegistryPackage(version),
    ...(version === '0.2.2-rc.5' ? ['@deepseek-ai/dsh-tool-executor-ptc'] : []),
    ...(version.startsWith('0.2.') ? ['@deepseek-ai/dsh-settings'] : [
      '@deepseek-ai/dsh-app-boot',
      '@deepseek-ai/dsh-error',
      '@deepseek-ai/dsh-launch-environment',
      '@deepseek-ai/dsh-session-data',
      '@deepseek-ai/dsh-session-data-persisted',
      '@deepseek-ai/dsh-session-persistence',
      '@deepseek-ai/dsh-session-projection-cache',
      '@deepseek-ai/dsh-session-store',
      '@deepseek-ai/dsh-storage',
      '@deepseek-ai/dsh-storage-domain',
      '@deepseek-ai/dsh-workspace',
    ]),
    ...(version === '0.2.2-alpha.2' ? [] : ['@deepseek-ai/dsh-fs-patch']),
  ]
}

function verifyPublishedPackageMatrix(versions) {
  const versionsByPackage = new Map()
  for (const version of versions) {
    for (const packageName of familyPackages(version)) {
      if (!versionsByPackage.has(packageName)) versionsByPackage.set(packageName, publishedVersions(packageName))
      if (!versionsByPackage.get(packageName).has(version)) {
        throw new Error(`published package matrix is missing ${packageName}@${version}`)
      }
    }
  }
}

function localArchive(path) {
  return `file:${path.replaceAll('\\', '/')}`
}

async function runPackedSmoke({ entryArchive, platformArchive, platformName, version, temporaryRoot }) {
  const consumer = join(temporaryRoot, `consumer-${version}`)
  const fixtureRoot = join(temporaryRoot, `fixture-${version}`)
  await mkdir(consumer)
  await mkdir(fixtureRoot)
  await writeFile(join(fixtureRoot, 'notes.txt'), `packed native read ${version}\n`)

  const cordisVersions = CORDIS_VERSIONS.get(version)
  assert(cordisVersions !== undefined, `missing exact Cordis versions for DSH ${version}`)
  const cordisPackages = Object.fromEntries([
    '@deepseek-ai/cordis',
    '@deepseek-ai/cordis-plugin-include',
    '@deepseek-ai/cordis-plugin-loader',
    '@deepseek-ai/cordis-plugin-group',
  ].map((name, index) => [name, cordisVersions[index]]))
  const dependencies = {
    ...cordisPackages,
    ...Object.fromEntries(familyPackages(version).map(name => [name, version])),
    'dsh-agentshim': localArchive(entryArchive),
    [platformName]: localArchive(platformArchive),
  }
  await writeFile(join(consumer, 'package.json'), `${JSON.stringify({
    private: true,
    type: 'module',
    dependencies,
  }, null, 2)}\n`)
  const platformOverride = `${entryManifest.name}>${platformName}`
  await writeFile(join(consumer, 'pnpm-workspace.yaml'), [
    'overrides:',
    `  ${JSON.stringify(platformOverride)}: ${JSON.stringify(dependencies[platformName])}`,
    '',
  ].join('\n'))
  runPnpm([
    'install',
    '--prefer-offline',
    '--ignore-scripts',
    '--no-frozen-lockfile',
    '--strict-peer-dependencies',
  ], { cwd: consumer })

  const expectedVersion = JSON.stringify(version)
  await writeFile(join(consumer, 'smoke.mjs'), `
import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { fileURLToPath } from 'node:url'
import { Context } from '@deepseek-ai/cordis'
import { ToolCallId } from '@deepseek-ai/dsh-llm'
import LocalFileSystem from '@deepseek-ai/dsh-fs-local'
import LocalJobRegistry from '@deepseek-ai/dsh-jobs-local'
import { bindScopeParent, createScope } from '@deepseek-ai/dsh-scope'
import SessionProjections from '@deepseek-ai/dsh-session-projection'
import SystemPrompt from '@deepseek-ai/dsh-system-prompt'
import ToolRuntime from '@deepseek-ai/dsh-tools'
import * as entry from 'dsh-agentshim'

const version = ${expectedVersion}
const root = process.env.AGENTSHIM_PACKED_FIXTURE
const { default: Loader } = await import('@deepseek-ai/cordis-plugin-loader')
const agentshim = Object.create(Loader.prototype).unwrapExports(entry)
assert.equal(agentshim, entry)
if (!version.startsWith('0.2.')) {
  const { evaluatePluginCompatibility, getDshRuntimeVersion } = await import('@deepseek-ai/dsh-app-boot')
  assert.equal(getDshRuntimeVersion(), version)
  assert.equal(evaluatePluginCompatibility(createRequire(import.meta.url)('dsh-agentshim/package.json')), undefined)
}
const resolvedEntry = import.meta.resolve('dsh-agentshim')
assert.match(resolvedEntry, /node_modules\\/dsh-agentshim\\/lib\\/index\\.js$/)
const resolvedPlatform = import.meta.resolve(process.env.AGENTSHIM_PACKED_PLATFORM)
assert.match(resolvedPlatform, /node_modules\\/${platformManifest.name}\\/agentshim_napi\\.node$/)
assert.equal(
  createRequire(resolvedEntry).resolve(process.env.AGENTSHIM_PACKED_PLATFORM),
  fileURLToPath(resolvedPlatform),
  'the packed entry must resolve the local platform archive',
)

console.log('packed smoke: validating entry resolution and noPrompt context')
const noPromptCtx = new Context()
await noPromptCtx.plugin(LocalFileSystem, { cwd: root })
const noPromptPlugin = await noPromptCtx.plugin(agentshim, {
  root,
  env: {},
  toolCallTimeoutMs: 600_000,
  captureRoot: process.env.AGENTSHIM_PACKED_CAPTURE,
})
await noPromptPlugin.dispose()

console.log('packed smoke: validating tool replacements and native execution')
const ctx = new Context()
if (!version.startsWith('0.2.')) {
  const { default: SessionData } = await import('@deepseek-ai/dsh-session-data-persisted')
  await ctx.plugin(SessionData)
}
await ctx.plugin(SessionProjections)
await ctx.plugin(SystemPrompt, {})
const systemPrompt = ctx.get('systemPrompt')
assert(systemPrompt !== undefined)
assert.equal(typeof systemPrompt.getSectionOrder, 'function')
assert.equal(typeof systemPrompt.getSectionOrder('TOOL_BASH'), 'number')
assert.equal(typeof systemPrompt.getSectionOrder('TOOL_READ'), 'number')
assert.equal(systemPrompt.getSectionOrder('TOOL_BASH'), 1000)
assert.equal(systemPrompt.getSectionOrder('TOOL_READ'), 1100)
await ctx.plugin(ToolRuntime)
await ctx.plugin(await import(${JSON.stringify(nativeRegistryPackage(version))}))
await ctx.plugin(LocalFileSystem, { cwd: root })

const inherited = {
  name: 'read',
  description: 'inherited read',
  parameters: { type: 'object', properties: {} },
  output: { schema: { type: 'string' }, render: (_args, value) => [{ type: 'text', text: value }] },
  execute: () => Promise.resolve('inherited'),
}
const inheritedBash = {
  ...inherited,
  name: 'bash',
  description: 'inherited bash',
}
const agent = {
  id: 'packed-preset-agent',
  session: { header: { cwd: root }, requestHeader: () => ({ config: {} }), append() {} },
  options: { provider: 'stub', model: 'stub' },
}
const presetKey = { preset: 'packed' }
await ctx.plugin(Object.assign(inner => {
  const standing = createScope(inner, presetKey)
  standing.ctx.tools.register(inherited)
  standing.ctx.tools.register(inheritedBash)
  if (version === '0.2.2-rc.5') {
    for (const name of ['grep', 'glob']) standing.ctx.tools.register({ ...inherited, name })
  }
  const scope = createScope(inner, agent)
  bindScopeParent(agent, presetKey)
  agent.ctx = scope.ctx
}, { inject: ['tools', 'systemPrompt'] }))

await ctx.plugin(LocalJobRegistry, {})
ctx.jobs.attachController('packed')
await ctx.plugin(inner => {
  inner.provide('agents', {
    get: id => id === agent.id ? agent : undefined,
    list: () => [],
  })
})

const plugin = await ctx.plugin(agentshim, {
  root,
  env: {},
  toolCallTimeoutMs: 600_000,
  captureRoot: process.env.AGENTSHIM_PACKED_CAPTURE,
})
ctx.emit('agent/created', { agent })

const replacement = agent.ctx.tools.get('read', agent)
assert.notEqual(replacement?.description, 'inherited read')
assert.match(replacement?.description ?? '', /numbered lines/)
const bashReplacement = agent.ctx.tools.get('bash', agent)
assert.notEqual(bashReplacement?.description, 'inherited bash')
if (version === '0.2.2-rc.5') {
  const { renderToolsSdkPy } = await import('@deepseek-ai/dsh-tool-executor-ptc')
  const names = ['read', 'grep', 'glob', 'run_program', 'bash', 'bash_status']
  const python = renderToolsSdkPy(names.map(name => {
    const tool = ctx.tools.get(name, agent)
    return { name, description: tool.description, parameters: tool.parameters, output: tool.output.schema }
  }))
  for (const name of names) assert(python.includes('async def ' + name))
  assert(!python.includes(': Any') && !python.includes('-> Any'))
}
const sectionNames = (await systemPrompt.assemble({ scope: agent })).sections.map(section => section.name)
const bashSection = sectionNames.indexOf('tool:bash')
const readSection = sectionNames.indexOf('tool:read')
assert.notEqual(bashSection, -1)
assert.notEqual(readSection, -1)
assert(bashSection < readSection)
const signal = new AbortController().signal
async function execute(name, args) {
  const { results } = await ctx.tools.execute({
    signal,
    calls: [{ type: 'tool-call', id: ToolCallId('packed-' + name), name, arguments: JSON.stringify(args) }],
    agent,
  })
  const { result } = results[0]
  assert.equal(result.isError, false, JSON.stringify(result))
  return result
}
const read = await execute('read', { path: 'notes.txt' })
assert(read.content[0].text.includes('packed native read ' + version))
const background = await execute('bash', {
  command: 'printf packed-output',
  description: 'Check background output delivery',
  run_in_background: true,
})
const jobId = background.value.jobId
const job = await ctx.jobs.wait(jobId, 10_000, agent.id)
assert.equal(job.status, 'completed', job.detail)
assert.equal(ctx.jobs.readAt(jobId, 0, agent.id).chunks.map(chunk => chunk.text).join(''), 'packed-output')
await plugin.dispose()
console.log('packed smoke: verified successfully')
process.exit(0)
`)

  const smokeEnv = {
    ...process.env,
    AGENTSHIM_PACKED_CAPTURE: join(temporaryRoot, `captures-${version}`),
    AGENTSHIM_PACKED_FIXTURE: fixtureRoot,
    AGENTSHIM_PACKED_PLATFORM: platformManifest.name,
  }
  delete smokeEnv.AGENTSHIM_DSH_NATIVE_DLL
  run(process.execPath, [join(consumer, 'smoke.mjs')], {
    cwd: consumer,
    env: smokeEnv,
    shell: false,
    timeout: 60_000,
  })
}

const pnpmVersion = run(pnpmCommand, ['--version'], { stdio: ['ignore', 'pipe', 'inherit'] }).stdout.trim()
assert.equal(pnpmVersion, '11.28.7', 'packed smoke requires pnpm 11.28.7; install it with npm install --global pnpm@11.28.7')

const temporaryRoot = await mkdtemp(join(tmpdir(), 'dsh-agentshim-packed-'))
try {
  const packDirectory = join(temporaryRoot, 'pack')
  const platformStage = join(temporaryRoot, 'platform')
  await mkdir(packDirectory)
  await mkdir(platformStage)
  await copyFile(join(adapterRoot, 'npm', platform, 'package.json'), join(platformStage, 'package.json'))
  await copyFile(join(repositoryRoot, 'LICENSE'), join(platformStage, 'LICENSE'))
  await copyFile(join(repositoryRoot, 'THIRD-PARTY-NOTICES'), join(platformStage, 'THIRD-PARTY-NOTICES'))
  await copyFile(nativeLibrary, join(platformStage, 'agentshim_napi.node'))

  runPnpm(['--config.ignore-scripts=true', 'pack', '--pack-destination', packDirectory], {
    cwd: adapterRoot,
  })
  runPnpm(['pack', '--pack-destination', packDirectory], { cwd: platformStage })
  const archives = (await readdir(packDirectory)).filter(name => name.endsWith('.tgz'))
  assert.equal(archives.length, 2, 'packed smoke requires one fresh entry and one fresh platform tarball')
  const entryArchiveName = `${entryManifest.name}-${entryManifest.version}.tgz`
  const platformArchiveName = `${platformManifest.name}-${platformManifest.version}.tgz`
  assert(archives.includes(entryArchiveName), `missing fresh entry tarball ${entryArchiveName}`)
  assert(archives.includes(platformArchiveName), `missing fresh platform tarball ${platformArchiveName}`)
  const entryArchive = join(packDirectory, entryArchiveName)
  const platformArchive = join(packDirectory, platformArchiveName)

  const matrix = process.argv.includes('--matrix')
  const versions = matrix ? PUBLISHED_DSH_VERSIONS : [TARGET_DSH_VERSION]
  if (matrix) verifyPublishedPackageMatrix(versions)
  for (const version of versions) {
    console.log(`packed smoke: DSH ${version}`)
    await runPackedSmoke({
      entryArchive,
      platformArchive,
      platformName: platformManifest.name,
      version,
      temporaryRoot,
    })
  }
} finally {
  await rm(temporaryRoot, { recursive: true, force: true })
}
