/// <reference types="vite/client" />

/** 构建期从 package.json 注入，避免界面里手写版本号与实际安装包不一致 */
declare const __APP_VERSION__: string;
