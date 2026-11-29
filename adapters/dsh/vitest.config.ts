import { defineConfig } from 'vitest/config'

const baseTestConfig = {
  testTimeout: 30_000,
  hookTimeout: 30_000,
}

export default defineConfig({
  test: {
    ...baseTestConfig,
    projects: [
      {
        test: {
          ...baseTestConfig,
          name: 'unit',
          include: [
            'tests/contracts.spec.ts',
            'tests/content.spec.ts',
            'tests/engine-pool.spec.ts',
            'tests/policy.spec.ts',
          ],
        },
      },
      {
        test: {
          ...baseTestConfig,
          name: 'native',
          include: [
            'tests/assembly.spec.ts',
            'tests/composition.spec.ts',
            'tests/native.spec.ts',
            'tests/real-server.e2e.ts',
          ],
          fileParallelism: false,
        },
      },
    ],
  },
})
