interface GameStatus {
    game_stats: GameStats
    next_drake_status: NextDrakeStatus;
    next_baron_status: NextBaronStatus;
    error_message: string | null;
}

interface GameStats {
    gameMode: string;
    gameTime: number;
    mapTerrain: string;
}

interface NextDrakeStatus {
    name: string;
    respawn_time: number;
}

interface NextBaronStatus {
    name: string;
    respawn_time: number;
}
