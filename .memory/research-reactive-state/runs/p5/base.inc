def clipboard as
    text: str | none = none
    older: list<str> = []
    fn copy(t: str) -> clipboard = clipboard(text=t, older=if self.text == none then self.older else [self.text] + self.older)
    fn get() -> str = if self.text == none then '' else self.text

