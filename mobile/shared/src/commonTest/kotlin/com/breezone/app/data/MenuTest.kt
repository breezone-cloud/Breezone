package com.breezone.app.data

import kotlin.test.Test
import kotlin.test.assertEquals

class MenuTest {
    private val sections = listOf("climate", "energy", "lights", "module:ambiance/ambiance").map { it to it }

    private fun InstallationMenu.shown() = arrange(sections) { _, b -> b.name }

    @Test
    fun withoutAMenuTheSectionsStayAsTheyAre() {
        assertEquals(sections.map { it.first }, InstallationMenu().shown())
    }

    @Test
    fun theMenuOrdersHidesAndAddsDashboards() {
        val menu = FzJson.decodeFromString(
            InstallationMenu.serializer(),
            """{"items": [{"id": "lights", "hidden": false}, {"id": "home_3d", "hidden": true},
                {"id": "board_1", "hidden": false, "board": {"name": "Soirée", "icon": "moon"}}, {"id": "climate", "hidden": true}], "can_edit": true}""",
        )
        assertEquals(listOf("lights", "module:ambiance/ambiance", "Soirée", "energy"), menu.shown())
        assertEquals(listOf(true, false, false), listOf("climate", "lights", null).map(menu::hides))
    }

    @Test
    fun aDashboardJustAddedGoesLast() {
        val menu = InstallationMenu(listOf(MenuItem("board_1", board = MenuBoard("Soirée", "moon"))))
        assertEquals(sections.map { it.first } + "Soirée", menu.shown())
    }
}
