#!/bin/bash

# 确保已安装wasm-pack
if ! command -v wasm-pack &> /dev/null
then
    echo "wasm-pack 未安装，正在安装..."
    curl https://rustwasm.github.io/wasm-pack/installer/init.sh -sSf | sh
fi

# 构建Wasm包
wasm-pack build --target web

# 将生成的文件复制到合适的位置
cp pkg/* .

echo "构建完成！请在浏览器中打开index.html开始游戏。"
