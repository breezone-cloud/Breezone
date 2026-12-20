package com.breezone.app.ui.home

import androidx.compose.ui.graphics.Color
import coil3.Image

/** The mean colour of a cover, for the background of the player (null when it cannot be read). */
expect fun Image.meanColor(): Color?
