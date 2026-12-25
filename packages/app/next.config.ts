import type { NextConfig } from 'vinext'

const isPagesDemo = process.env.VITE_YEOLLIN_DEMO === 'true'

const nextConfig: NextConfig = {
  assetPrefix: isPagesDemo ? process.env.VITE_YEOLLIN_BASE_PATH : undefined,
  output: 'export',
}

export default nextConfig
