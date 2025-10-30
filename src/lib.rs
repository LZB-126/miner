use wasm_bindgen::prelude::*;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, KeyboardEvent, Window};
use rand::Rng;
use std::f64::consts::PI;
use chrono::prelude::*;

// 游戏对象的位置和尺寸
#[derive(Debug, Clone, Copy)]
struct Position {
    x: f64,
    y: f64,
}

#[derive(Debug, Clone, Copy)]
struct Size {
    width: f64,
    height: f64,
}

// 游戏元素
#[derive(Debug, Clone)]
struct Gold {
    position: Position,
    size: Size,
    value: u32,
    collected: bool,
}

#[derive(Debug, Clone)]
struct Rock {
    position: Position,
    size: Size,
    weight: f64, // 影响拉取速度
    collected: bool,
}

// 钩子状态
#[derive(Debug, Clone, PartialEq)]
enum HookState {
    Idle,       // 闲置状态
    Thrown,     // 已抛出
    Retracting, // 收回中
}

#[derive(Debug, Clone)]
struct Hook {
    position: Position,
    angle: f64,       // 角度（弧度）
    length: f64,      // 当前长度
    max_length: f64,  // 最大长度
    state: HookState,
    speed: f64,       // 移动速度
    caught_gold: Option<usize>, // 抓到的金矿索引
    caught_rock: Option<usize>, // 抓到的石头索引
}

// 游戏状态
#[derive(Debug, Clone)]
struct GameState {
    miner_position: Position,
    hook: Hook,
    golds: Vec<Gold>,
    rocks: Vec<Rock>,
    score: u32,
    time_left: i32,
    game_over: bool,
    last_time: DateTime<Utc>,
}

#[wasm_bindgen]
pub struct GoldMinerGame {
    canvas: HtmlCanvasElement,
    ctx: CanvasRenderingContext2d,
    state: GameState,
    width: f64,
    height: f64,
    animation_id: Option<u32>,
}

#[wasm_bindgen]
impl GoldMinerGame {
    #[wasm_bindgen(constructor)]
    pub fn new(canvas: HtmlCanvasElement) -> Result<GoldMinerGame, JsValue> {
        let ctx = canvas
            .get_context("2d")?
            .unwrap()
            .dyn_into::<CanvasRenderingContext2d>()?;
        
        let width = canvas.width() as f64;
        let height = canvas.height() as f64;
        
        // 初始化游戏状态
        let initial_state = GameState {
            miner_position: Position {
                x: width / 2.0,
                y: 50.0,
            },
            hook: Hook {
                position: Position {
                    x: width / 2.0,
                    y: 50.0,
                },
                angle: PI / 2.0, // 初始向下
                length: 0.0,
                max_length: height - 100.0,
                state: HookState::Idle,
                speed: 5.0,
                caught_gold: None,
                caught_rock: None,
            },
            golds: Vec::new(),
            rock: Vec::new(),
            score: 0,
            time_left: 60, // 60秒游戏时间
            game_over: false,
            last_time: Utc::now(),
        };
        
        let mut game = GoldMinerGame {
            canvas,
            ctx,
            state: initial_state,
            width,
            height,
            animation_id: None,
        };
        
        // 生成初始金矿和石头
        game.spawn_golds_and_rocks(10);
        
        Ok(game)
    }
    
    // 生成金矿和石头
    fn spawn_golds_and_rocks(&mut self, count: usize) {
        let mut rng = rand::thread_rng();
        
        for _ in 0..count {
            // 随机位置（避免太靠近顶部）
            let x = rng.gen_range(50.0..self.width - 50.0);
            let y = rng.gen_range(150.0..self.height - 50.0);
            
            // 70%概率生成金矿，30%生成石头
            if rng.gen_bool(0.7) {
                let size = rng.gen_range(15.0..30.0);
                self.state.golds.push(Gold {
                    position: Position { x, y },
                    size: Size { width: size, height: size },
                    value: (size * 2.0) as u32,
                    collected: false,
                });
            } else {
                let size = rng.gen_range(20.0..40.0);
                self.state.rock.push(Rock {
                    position: Position { x, y },
                    size: Size { width: size, height: size },
                    weight: size / 10.0,
                    collected: false,
                });
            }
        }
    }
    
    // 开始游戏
    pub fn start(&mut self) {
        self.animation_id = Some(self.animate());
    }
    
    // 动画循环
    fn animate(&mut self) -> u32 {
        let f = self.clone();
        let closure = Closure::wrap(Box::new(move || {
            let mut game = f;
            game.update();
            game.render();
            
            if !game.state.game_over {
                game.animation_id = Some(game.animate());
            }
        }) as Box<dyn FnMut()>);
        
        web_sys::window()
            .unwrap()
            .request_animation_frame(closure.as_ref().unchecked_ref())
            .unwrap_throw();
        
        closure.forget();
        0 // 实际ID由request_animation_frame返回，这里只是占位
    }
    
    // 更新游戏状态
    fn update(&mut self) {
        // 检查时间更新
        let now = Utc::now();
        let duration = now.signed_duration_since(self.state.last_time);
        
        if duration.num_seconds() >= 1 {
            self.state.time_left -= 1;
            self.state.last_time = now;
            
            // 检查游戏是否结束
            if self.state.time_left <= 0 {
                self.state.game_over = true;
                return;
            }
        }
        
        // 更新钩子状态
        match self.state.hook.state {
            HookState::Idle => {}
            
            HookState::Thrown => {
                // 增加钩子长度
                self.state.hook.length += self.state.hook.speed;
                
                // 计算钩子位置
                let dx = self.state.hook.length * self.state.hook.angle.sin();
                let dy = self.state.hook.length * self.state.hook.angle.cos();
                
                self.state.hook.position.x = self.state.miner_position.x + dx;
                self.state.hook.position.y = self.state.miner_position.y + dy;
                
                // 检查是否达到最大长度或触底
                if self.state.hook.length >= self.state.hook.max_length || 
                   self.state.hook.position.y >= self.height - 20.0 {
                    self.state.hook.state = HookState::Retracting;
                }
                
                // 检查是否勾到金矿或石头
                self.check_collisions();
            }
            
            HookState::Retracting => {
                // 如果勾到了东西，减慢收回速度
                let speed_multiplier = if self.state.hook.caught_gold.is_some() || 
                                          self.state.hook.caught_rock.is_some() {
                    0.5 // 勾到东西时速度减半
                } else {
                    1.0
                };
                
                // 减少钩子长度
                self.state.hook.length -= self.state.hook.speed * speed_multiplier;
                
                // 计算钩子位置
                let dx = self.state.hook.length * self.state.hook.angle.sin();
                let dy = self.state.hook.length * self.state.hook.angle.cos();
                
                self.state.hook.position.x = self.state.miner_position.x + dx;
                self.state.hook.position.y = self.state.miner_position.y + dy;
                
                // 如果勾到了东西，更新其位置
                if let Some(idx) = self.state.hook.caught_gold {
                    if idx < self.state.golds.len() {
                        self.state.golds[idx].position = self.state.hook.position;
                    }
                }
                
                if let Some(idx) = self.state.hook.caught_rock {
                    if idx < self.state.rock.len() {
                        self.state.rock[idx].position = self.state.hook.position;
                    }
                }
                
                // 检查是否收回
                if self.state.hook.length <= 0.0 {
                    // 收集金矿
                    if let Some(idx) = self.state.hook.caught_gold {
                        if idx < self.state.golds.len() && !self.state.golds[idx].collected {
                            self.state.score += self.state.golds[idx].value;
                            self.state.golds[idx].collected = true;
                        }
                    }
                    
                    // 重置钩子状态
                    self.state.hook = Hook {
                        position: self.state.miner_position,
                        angle: PI / 2.0,
                        length: 0.0,
                        max_length: self.height - 100.0,
                        state: HookState::Idle,
                        speed: 5.0,
                        caught_gold: None,
                        caught_rock: None,
                    };
                    
                    // 如果金矿数量少了，生成新的
                    let active_golds = self.state.golds.iter().filter(|g| !g.collected).count();
                    let active_rocks = self.state.rock.iter().filter(|r| !r.collected).count();
                    
                    if active_golds + active_rocks < 5 {
                        self.spawn_golds_and_rocks(5);
                    }
                }
            }
        }
    }
    
    // 检查碰撞
    fn check_collisions(&mut self) {
        // 检查与金矿的碰撞
        for (i, gold) in self.state.golds.iter_mut().enumerate() {
            if !gold.collected && self.is_colliding(
                self.state.hook.position,
                Size { width: 5.0, height: 5.0 },
                gold.position,
                gold.size
            ) {
                self.state.hook.caught_gold = Some(i);
                self.state.hook.state = HookState::Retracting;
                return;
            }
        }
        
        // 检查与石头的碰撞
        for (i, rock) in self.state.rock.iter_mut().enumerate() {
            if !rock.collected && self.is_colliding(
                self.state.hook.position,
                Size { width: 5.0, height: 5.0 },
                rock.position,
                rock.size
            ) {
                self.state.hook.caught_rock = Some(i);
                self.state.hook.state = HookState::Retracting;
                return;
            }
        }
    }
    
    // 检查两个矩形是否碰撞
    fn is_colliding(&self, pos1: Position, size1: Size, pos2: Position, size2: Size) -> bool {
        pos1.x < pos2.x + size2.width &&
        pos1.x + size1.width > pos2.x &&
        pos1.y < pos2.y + size2.height &&
        pos1.y + size1.height > pos2.y
    }
    
    // 渲染游戏
    fn render(&self) {
        // 清空画布
        self.ctx.clear_rect(0.0, 0.0, self.width, self.height);
        
        // 绘制背景
        self.render_background();
        
        // 绘制矿工
        self.render_miner();
        
        // 绘制钩子
        self.render_hook();
        
        // 绘制金矿
        for gold in &self.state.golds {
            if !gold.collected {
                self.render_gold(gold);
            }
        }
        
        // 绘制石头
        for rock in &self.state.rock {
            if !rock.collected {
                self.render_rock(rock);
            }
        }
        
        // 绘制分数和时间
        self.render_hud();
        
        // 如果游戏结束，显示游戏结束画面
        if self.state.game_over {
            self.render_game_over();
        }
    }
    
    // 绘制背景
    fn render_background(&self) {
        // 天空
        self.ctx.set_fill_style(&JsValue::from_str("#87CEEB"));
        self.ctx.fill_rect(0.0, 0.0, self.width, self.height);
        
        // 地面
        self.ctx.set_fill_style(&JsValue::from_str("#8B4513"));
        self.ctx.fill_rect(0.0, self.height - 50.0, self.width, 50.0);
    }
    
    // 绘制矿工
    fn render_miner(&self) {
        // 矿工身体
        self.ctx.set_fill_style(&JsValue::from_str("#FFA500"));
        self.ctx.begin_path();
        self.ctx.arc(
            self.state.miner_position.x,
            self.state.miner_position.y,
            30.0,
            0.0,
            2.0 * PI,
        );
        self.ctx.fill();
        
        // 矿工帽子
        self.ctx.set_fill_style(&JsValue::from_str("#000000"));
        self.ctx.fill_rect(
            self.state.miner_position.x - 20.0,
            self.state.miner_position.y - 40.0,
            40.0,
            20.0,
        );
    }
    
    // 绘制钩子
    fn render_hook(&self) {
        // 绘制绳子
        self.ctx.set_stroke_style(&JsValue::from_str("#000000"));
        self.ctx.set_line_width(2.0);
        self.ctx.begin_path();
        self.ctx.move_to(
            self.state.miner_position.x,
            self.state.miner_position.y,
        );
        self.ctx.line_to(
            self.state.hook.position.x,
            self.state.hook.position.y,
        );
        self.ctx.stroke();
        
        // 绘制钩子
        self.ctx.set_fill_style(&JsValue::from_str("#808080"));
        self.ctx.begin_path();
        self.ctx.arc(
            self.state.hook.position.x,
            self.state.hook.position.y,
            5.0,
            0.0,
            2.0 * PI,
        );
        self.ctx.fill();
    }
    
    // 绘制金矿
    fn render_gold(&self, gold: &Gold) {
        self.ctx.set_fill_style(&JsValue::from_str("#FFD700"));
        self.ctx.begin_path();
        self.ctx.arc(
            gold.position.x,
            gold.position.y,
            gold.size.width / 2.0,
            0.0,
            2.0 * PI,
        );
        self.ctx.fill();
        
        // 增加一些纹理
        self.ctx.set_fill_style(&JsValue::from_str("#FFA500"));
        self.ctx.begin_path();
        self.ctx.arc(
            gold.position.x - gold.size.width / 6.0,
            gold.position.y - gold.size.height / 6.0,
            gold.size.width / 6.0,
            0.0,
            2.0 * PI,
        );
        self.ctx.fill();
    }
    
    // 绘制石头
    fn render_rock(&self, rock: &Rock) {
        self.ctx.set_fill_style(&JsValue::from_str("#696969"));
        self.ctx.begin_path();
        self.ctx.arc(
            rock.position.x,
            rock.position.y,
            rock.size.width / 2.0,
            0.0,
            2.0 * PI,
        );
        self.ctx.fill();
        
        // 增加一些纹理
        self.ctx.set_fill_style(&JsValue::from_str("#808080"));
        self.ctx.begin_path();
        self.ctx.arc(
            rock.position.x + rock.size.width / 6.0,
            rock.position.y - rock.size.height / 6.0,
            rock.size.width / 8.0,
            0.0,
            2.0 * PI,
        );
        self.ctx.fill();
    }
    
    // 绘制HUD（分数和时间）
    fn render_hud(&self) {
        // 绘制分数
        self.ctx.set_fill_style(&JsValue::from_str("#000000"));
        self.ctx.set_font("20px Arial");
        let score_text = format!("分数: {}", self.state.score);
        self.ctx.fill_text(&score_text, 20.0, 30.0).unwrap();
        
        // 绘制剩余时间
        let time_text = format!("时间: {}秒", self.state.time_left);
        self.ctx.fill_text(&time_text, self.width - 120.0, 30.0).unwrap();
    }
    
    // 绘制游戏结束画面
    fn render_game_over(&self) {
        // 半透明背景
        self.ctx.set_fill_style(&JsValue::from_str("rgba(0, 0, 0, 0.7)"));
        self.ctx.fill_rect(0.0, 0.0, self.width, self.height);
        
        // 游戏结束文字
        self.ctx.set_fill_style(&JsValue::from_str("#FFFFFF"));
        self.ctx.set_font("40px Arial");
        self.ctx.fill_text("游戏结束", self.width / 2.0 - 100.0, self.height / 2.0 - 30.0).unwrap();
        
        // 最终分数
        let final_score = format!("最终分数: {}", self.state.score);
        self.ctx.set_font("24px Arial");
        self.ctx.fill_text(&final_score, self.width / 2.0 - 90.0, self.height / 2.0 + 20.0).unwrap();
        
        // 重新开始提示
        self.ctx.set_font("18px Arial");
        self.ctx.fill_text("按R键重新开始", self.width / 2.0 - 80.0, self.height / 2.0 + 60.0).unwrap();
    }
    
    // 处理键盘事件
    pub fn handle_key_down(&mut self, event: KeyboardEvent) {
        let key = event.key();
        
        // 空格键抛出或收回钩子
        if key == " " {
            match self.state.hook.state {
                HookState::Idle => {
                    self.state.hook.state = HookState::Thrown;
                }
                HookState::Thrown => {
                    self.state.hook.state = HookState::Retracting;
                }
                HookState::Retracting => {}
            }
        }
        
        // 左右方向键旋转钩子
        if self.state.hook.state == HookState::Idle {
            match key.as_str() {
                "ArrowLeft" => {
                    self.state.hook.angle += 0.1;
                    // 限制角度范围
                    if self.state.hook.angle > PI * 1.2 {
                        self.state.hook.angle = PI * 1.2;
                    }
                }
                "ArrowRight" => {
                    self.state.hook.angle -= 0.1;
                    // 限制角度范围
                    if self.state.hook.angle < PI * 0.8 {
                        self.state.hook.angle = PI * 0.8;
                    }
                }
                _ => {}
            }
        }
        
        // R键重新开始游戏
        if key == "r" && self.state.game_over {
            self.reset_game();
        }
    }
    
    // 重置游戏
    fn reset_game(&mut self) {
        self.state = GameState {
            miner_position: Position {
                x: self.width / 2.0,
                y: 50.0,
            },
            hook: Hook {
                position: Position {
                    x: self.width / 2.0,
                    y: 50.0,
                },
                angle: PI / 2.0,
                length: 0.0,
                max_length: self.height - 100.0,
                state: HookState::Idle,
                speed: 5.0,
                caught_gold: None,
                caught_rock: None,
            },
            golds: Vec::new(),
            rock: Vec::new(),
            score: 0,
            time_left: 60,
            game_over: false,
            last_time: Utc::now(),
        };
        
        self.spawn_golds_and_rocks(10);
        self.start();
    }
}

// 为了能够克隆GoldMinerGame用于闭包
impl Clone for GoldMinerGame {
    fn clone(&self) -> Self {
        // 这里我们只克隆必要的部分，实际应用中可能需要更复杂的逻辑
        GoldMinerGame {
            canvas: self.canvas.clone(),
            ctx: self.ctx.clone(),
            state: self.state.clone(),
            width: self.width,
            height: self.height,
            animation_id: self.animation_id,
        }
    }
}
