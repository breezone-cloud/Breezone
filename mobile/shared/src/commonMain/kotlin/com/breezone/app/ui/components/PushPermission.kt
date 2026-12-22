package com.breezone.app.ui.components

import androidx.compose.runtime.Composable

/** Asks the system to let this app show notifications; false when refused. */
@Composable
expect fun rememberPushPermission(): suspend () -> Boolean
