interface GameEvent {
    eventID: number;
    eventName: string;
    eventTime: number;
}

interface GameEvents {
    events: GameEvent[];
}